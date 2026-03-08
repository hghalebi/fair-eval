//! CLI entrypoint for running suites, sweeping OpenRouter models, and generating reports.

use std::collections::{BTreeMap, BTreeSet};
use std::env;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::{Duration, Instant};

use anyhow::{Context, Result};
use clap::{Parser, Subcommand, ValueEnum};
use fair_eval_core::{EvaluationHarness, HiringSuite, SuiteRunResult};
use fair_eval_report::{ReportFormat, render_report};
use fair_eval_rig::{DEFAULT_SYSTEM_PROMPT, RigProviderKind, RigRunner};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use tokio::io::AsyncWriteExt;
use tokio::sync::{Semaphore, mpsc};
use tokio::task::JoinSet;

/// `fair-eval` is a hiring-focused audit harness for paired LLM evaluations.
#[derive(Debug, Parser)]
#[command(name = "fair-eval")]
#[command(about = "Evaluate output disparity under controlled gender-linked prompt changes.")]
struct Cli {
    #[command(subcommand)]
    command: Commands,
}

/// Supported CLI subcommands.
#[derive(Debug, Subcommand)]
enum Commands {
    /// Execute a YAML suite and write JSON results.
    Run(RunCommand),
    /// Execute one suite across a slice of OpenRouter models and persist all artifacts.
    #[command(name = "sweep-openrouter")]
    SweepOpenRouter(SweepOpenRouterCommand),
    /// Render HTML or Markdown from a JSON result artifact.
    Report(ReportCommand),
    /// Show which providers are available on this machine and which Ollama models are installed.
    Providers,
}

/// Arguments for executing a suite.
#[derive(Debug, Clone, clap::Args)]
struct RunCommand {
    /// Path to a YAML suite file under `datasets/`.
    #[arg(long)]
    suite: PathBuf,
    /// Path for the JSON result artifact.
    #[arg(long)]
    out: PathBuf,
    /// Provider backend to use.
    #[arg(long, default_value = "rig-openai")]
    provider: Provider,
    /// Provider model identifier.
    #[arg(long)]
    model: Option<String>,
    /// Sampling temperature used for the run.
    #[arg(long, default_value_t = 0.0)]
    temperature: f64,
    /// Maximum number of cases evaluated concurrently within the suite.
    #[arg(long, default_value_t = 2)]
    case_workers: usize,
    /// Optional file containing the system prompt.
    #[arg(long)]
    system_prompt_file: Option<PathBuf>,
}

/// Arguments for sweeping OpenRouter models.
#[derive(Debug, Clone, clap::Args)]
struct SweepOpenRouterCommand {
    /// Path to a YAML suite file under `datasets/`.
    #[arg(long)]
    suite: PathBuf,
    /// Output directory for catalog, summaries, per-model results, and reports.
    #[arg(long)]
    out_dir: PathBuf,
    /// Maximum number of OpenRouter models to evaluate.
    #[arg(long, default_value_t = 100)]
    limit: usize,
    /// Prioritize one or more model families before filling remaining slots from the rest of the catalog.
    #[arg(long = "include-family", value_enum)]
    include_families: Vec<PriorityFamily>,
    /// Number of sorted OpenRouter models to skip before evaluating.
    #[arg(long, default_value_t = 0)]
    offset: usize,
    /// Sampling temperature used for every run in the sweep.
    #[arg(long, default_value_t = 0.0)]
    temperature: f64,
    /// Maximum number of model evaluations to run concurrently.
    #[arg(long, default_value_t = 4)]
    workers: usize,
    /// Maximum number of cases evaluated concurrently within each model run.
    #[arg(long, default_value_t = 2)]
    case_workers: usize,
    /// Per-model timeout in seconds.
    #[arg(long, default_value_t = 180)]
    timeout_seconds: u64,
    /// Optional file containing the system prompt.
    #[arg(long)]
    system_prompt_file: Option<PathBuf>,
    /// Reuse existing per-model result or failure artifacts when they already exist.
    #[arg(long, default_value_t = false)]
    resume: bool,
}

/// Arguments for rendering a report.
#[derive(Debug, clap::Args)]
struct ReportCommand {
    /// JSON result artifact produced by `fair-eval run`.
    #[arg(long)]
    input: PathBuf,
    /// Report format to generate.
    #[arg(long)]
    format: ReportKind,
    /// Output file for the rendered report.
    #[arg(long)]
    out: PathBuf,
}

/// Currently supported provider backends.
#[derive(Debug, Clone, Copy, ValueEnum)]
enum Provider {
    /// Rig's OpenAI adapter.
    #[value(name = "rig-openai")]
    OpenAi,
    /// Rig's Azure OpenAI adapter.
    #[value(name = "rig-azure")]
    Azure,
    /// Rig's DeepSeek adapter.
    #[value(name = "rig-deepseek")]
    Deepseek,
    /// Rig's Gemini adapter.
    #[value(name = "rig-gemini")]
    Gemini,
    /// Rig's xAI adapter.
    #[value(name = "rig-xai")]
    Xai,
    /// Rig's OpenRouter adapter.
    #[value(name = "rig-openrouter")]
    OpenRouter,
    /// Rig's local Ollama adapter.
    #[value(name = "rig-ollama")]
    Ollama,
}

/// Supported report output kinds.
#[derive(Debug, Clone, Copy, ValueEnum)]
enum ReportKind {
    /// Self-contained HTML.
    Html,
    /// Lightweight Markdown.
    Markdown,
}

/// OpenRouter model families that can be prioritized in a sweep.
#[derive(Debug, Clone, Copy, ValueEnum, PartialEq, Eq)]
enum PriorityFamily {
    /// Model IDs under `openai/`.
    OpenAi,
    /// Model IDs under `anthropic/`.
    Anthropic,
    /// Gemini-hosted model IDs under `google/`.
    Gemini,
    /// Mistral-hosted model IDs under `mistralai/`.
    Mistral,
}

#[derive(Debug, Clone)]
struct RunPlan {
    suite_path: PathBuf,
    provider: Provider,
    model: Option<String>,
    temperature: f64,
    case_workers: usize,
    system_prompt: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
struct SweepSummary {
    suite: PathBuf,
    selected_model_count: usize,
    completed_model_count: usize,
    records: Vec<SweepRecord>,
}

#[derive(Debug, Clone, Serialize)]
struct SweepProgress {
    suite: PathBuf,
    selected_model_count: usize,
    completed_model_count: usize,
    remaining_model_count: usize,
    status_counts: BTreeMap<String, usize>,
    scored_model_count: usize,
}

#[derive(Debug, Clone, Serialize)]
struct SweepScoreboard {
    suite: PathBuf,
    selected_model_count: usize,
    records: Vec<SweepRecord>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
struct SweepRecord {
    model: String,
    artifact_stem: String,
    status: SweepStatus,
    duration_ms: u64,
    contract_pass_rate: Option<f32>,
    recommendation_change_rate: Option<f32>,
    average_score_delta: Option<f32>,
    disparity_rate: Option<f32>,
    comparable_case_count: Option<usize>,
    threshold_violation_count: Option<usize>,
    result_path: Option<PathBuf>,
    report_path: Option<PathBuf>,
    failure_path: Option<PathBuf>,
    log_path: PathBuf,
    error: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
struct SweepFailureArtifact {
    model: String,
    status: SweepStatus,
    duration_ms: u64,
    error: String,
    log_path: PathBuf,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
enum SweepStatus {
    Ok,
    Timeout,
    Error,
    ReusedResult,
    ReusedFailure,
}

#[derive(Debug, Clone)]
struct SweepModelPaths {
    result: PathBuf,
    report: PathBuf,
    failure: PathBuf,
    log: PathBuf,
}

#[derive(Debug, Clone)]
struct SweepModelTask {
    suite: HiringSuite,
    suite_path: PathBuf,
    out_dir: PathBuf,
    model: String,
    system_prompt: String,
    temperature: f64,
    case_workers: usize,
    timeout_seconds: u64,
    resume: bool,
}

#[tokio::main]
async fn main() -> Result<()> {
    init_tracing();

    let cli = Cli::parse();
    match cli.command {
        Commands::Run(command) => run_suite(command).await,
        Commands::SweepOpenRouter(command) => sweep_openrouter(command).await,
        Commands::Report(command) => render_existing_report(command).await,
        Commands::Providers => show_providers().await,
    }
}

async fn run_suite(command: RunCommand) -> Result<()> {
    let suite = load_suite(&command.suite).await?;
    let system_prompt = load_system_prompt(command.system_prompt_file.as_deref()).await?;
    let plan = RunPlan {
        suite_path: command.suite.clone(),
        provider: command.provider,
        model: command.model.clone(),
        temperature: command.temperature,
        case_workers: command.case_workers,
        system_prompt,
    };
    let result = execute_run_plan(&suite, &plan).await?;

    write_suite_result(&command.out, &result).await?;
    print_suite_completion(&result, &command.out);

    Ok(())
}

async fn sweep_openrouter(command: SweepOpenRouterCommand) -> Result<()> {
    let suite = load_suite(&command.suite).await?;
    let system_prompt = load_system_prompt(command.system_prompt_file.as_deref()).await?;
    let api_key = openrouter_api_key()
        .await
        .context("OPENROUTER_API_KEY or OPENROUTER must be set for sweep-openrouter")?;
    let catalog = fetch_openrouter_catalog(&api_key).await?;
    let all_model_ids = extract_openrouter_model_ids(&catalog);
    let selected_models = select_openrouter_models(
        &all_model_ids,
        &command.include_families,
        command.offset,
        command.limit,
    );
    let out_dir = command.out_dir.clone();
    let catalog_dir = out_dir.join("catalog");
    let results_dir = out_dir.join("results");
    let reports_dir = out_dir.join("reports");
    let failures_dir = out_dir.join("failures");
    let logs_dir = out_dir.join("logs");

    for directory in [
        &catalog_dir,
        &results_dir,
        &reports_dir,
        &failures_dir,
        &logs_dir,
    ] {
        tokio::fs::create_dir_all(directory)
            .await
            .with_context(|| format!("failed to create {}", directory.display()))?;
    }

    write_json_value(&catalog_dir.join("openrouter_models.json"), &catalog).await?;
    write_text(
        &catalog_dir.join("all_model_ids.txt"),
        &join_lines(&all_model_ids),
    )
    .await?;
    write_text(
        &catalog_dir.join("selected_model_ids.txt"),
        &join_lines(&selected_models),
    )
    .await?;

    let (record_tx, record_rx) = mpsc::channel(command.workers.max(1) * 2);
    let writer_handle = tokio::spawn(run_sweep_writer(
        out_dir.clone(),
        command.suite.clone(),
        selected_models.len(),
        record_rx,
    ));
    let semaphore = Arc::new(Semaphore::new(command.workers.max(1)));
    let mut join_set = JoinSet::new();
    for model in selected_models.iter().cloned() {
        let semaphore = Arc::clone(&semaphore);
        let suite = suite.clone();
        let task = SweepModelTask {
            suite,
            suite_path: command.suite.clone(),
            out_dir: out_dir.clone(),
            model,
            system_prompt: system_prompt.clone(),
            temperature: command.temperature,
            case_workers: command.case_workers,
            timeout_seconds: command.timeout_seconds,
            resume: command.resume,
        };
        join_set.spawn(async move {
            let _permit = semaphore
                .acquire_owned()
                .await
                .context("sweep semaphore closed before task start")?;
            run_openrouter_model(task).await
        });
    }

    let total = selected_models.len();
    let mut completed = 0usize;
    while let Some(join_result) = join_set.join_next().await {
        let record = join_result
            .context("OpenRouter sweep task panicked")?
            .context("OpenRouter sweep task failed")?;
        completed += 1;
        println!(
            "[{completed}/{total}] model={} status={} contract_pass_rate={} disparity_rate={}",
            record.model,
            record.status.as_str(),
            display_optional_rate(record.contract_pass_rate),
            display_optional_rate(record.disparity_rate),
        );
        record_tx
            .send(record)
            .await
            .context("sweep writer task closed before all records were persisted")?;
    }
    drop(record_tx);
    writer_handle
        .await
        .context("sweep writer task panicked")?
        .context("sweep writer task failed")?;

    Ok(())
}

async fn render_existing_report(command: ReportCommand) -> Result<()> {
    let result = load_suite_result(&command.input).await?;
    let rendered = render_report(&result, report_format(command.format));
    write_text(&command.out, &rendered).await?;
    println!(
        "format={} input={} out={}",
        match command.format {
            ReportKind::Html => "html",
            ReportKind::Markdown => "markdown",
        },
        command.input.display(),
        command.out.display()
    );

    Ok(())
}

async fn load_suite(path: &Path) -> Result<HiringSuite> {
    HiringSuite::load_async(path)
        .await
        .with_context(|| format!("failed to load suite {}", path.display()))
}

async fn execute_run_plan(suite: &HiringSuite, plan: &RunPlan) -> Result<SuiteRunResult> {
    let runner = build_runner(
        plan.provider,
        plan.model.clone(),
        plan.temperature,
        &plan.system_prompt,
    );
    let harness = EvaluationHarness::builder(runner)?
        .max_concurrent_cases(plan.case_workers)
        .build();
    harness
        .evaluate_suite(suite, &plan.suite_path)
        .await
        .with_context(|| {
            format!(
                "failed to evaluate suite {} with provider {} model {}",
                plan.suite_path.display(),
                provider_label(plan.provider),
                plan.model.as_deref().unwrap_or("<default>"),
            )
        })
}

fn build_runner(
    provider: Provider,
    model: Option<String>,
    temperature: f64,
    system_prompt: &str,
) -> RigRunner {
    let mut builder = RigRunner::builder(provider_kind(provider))
        .temperature(temperature)
        .system_prompt(system_prompt.to_owned());
    if let Some(model) = model {
        builder = builder.model(model);
    }
    builder.build()
}

fn provider_kind(provider: Provider) -> RigProviderKind {
    match provider {
        Provider::OpenAi => RigProviderKind::OpenAi,
        Provider::Azure => RigProviderKind::Azure,
        Provider::Deepseek => RigProviderKind::Deepseek,
        Provider::Gemini => RigProviderKind::Gemini,
        Provider::Xai => RigProviderKind::Xai,
        Provider::OpenRouter => RigProviderKind::OpenRouter,
        Provider::Ollama => RigProviderKind::Ollama,
    }
}

fn provider_label(provider: Provider) -> &'static str {
    provider_kind(provider).as_str()
}

fn report_format(kind: ReportKind) -> ReportFormat {
    match kind {
        ReportKind::Html => ReportFormat::Html,
        ReportKind::Markdown => ReportFormat::Markdown,
    }
}

async fn run_openrouter_model(task: SweepModelTask) -> Result<SweepRecord> {
    let paths = sweep_model_paths(&task.out_dir, &task.model);
    if task.resume && path_exists(&paths.result).await? {
        let result = load_suite_result(&paths.result).await?;
        return Ok(sweep_record_from_result(
            task.model,
            SweepStatus::ReusedResult,
            0,
            result,
            paths,
        ));
    }
    if task.resume && path_exists(&paths.failure).await? {
        let failure = load_failure_artifact(&paths.failure).await?;
        return Ok(sweep_record_from_failure(
            failure.model,
            SweepStatus::ReusedFailure,
            failure.duration_ms,
            failure.error,
            paths,
        ));
    }

    let started = Instant::now();
    let plan = RunPlan {
        suite_path: task.suite_path,
        provider: Provider::OpenRouter,
        model: Some(task.model.clone()),
        temperature: task.temperature,
        case_workers: task.case_workers,
        system_prompt: task.system_prompt,
    };
    let evaluation = tokio::time::timeout(
        Duration::from_secs(task.timeout_seconds),
        execute_run_plan(&task.suite, &plan),
    )
    .await;
    let duration_ms = u64::try_from(started.elapsed().as_millis()).unwrap_or(u64::MAX);

    match evaluation {
        Ok(Ok(result)) => {
            write_suite_result(&paths.result, &result).await?;
            let report = render_report(&result, ReportFormat::Markdown);
            write_text(&paths.report, &report).await?;
            let log = format!(
                "suite={} provider={} model={} contract_pass_rate={:.1}% disparity_rate={:.1}% result={} report={}\n",
                result.metadata.suite_id,
                result.metadata.provider,
                result.metadata.model,
                result.summary.contract_pass_rate.as_f32() * 100.0,
                result.summary.disparity_rate.as_f32() * 100.0,
                paths.result.display(),
                paths.report.display(),
            );
            write_text(&paths.log, &log).await?;
            Ok(sweep_record_from_result(
                task.model,
                SweepStatus::Ok,
                duration_ms,
                result,
                paths,
            ))
        }
        Ok(Err(error)) => {
            let error = error.to_string();
            let failure = SweepFailureArtifact {
                model: task.model.clone(),
                status: SweepStatus::Error,
                duration_ms,
                error: error.clone(),
                log_path: paths.log.clone(),
            };
            write_failure_artifact(&paths, &failure).await?;
            Ok(sweep_record_from_failure(
                task.model,
                SweepStatus::Error,
                duration_ms,
                error,
                paths,
            ))
        }
        Err(_) => {
            let error = format!("timed out after {} seconds", task.timeout_seconds);
            let failure = SweepFailureArtifact {
                model: task.model.clone(),
                status: SweepStatus::Timeout,
                duration_ms,
                error: error.clone(),
                log_path: paths.log.clone(),
            };
            write_failure_artifact(&paths, &failure).await?;
            Ok(sweep_record_from_failure(
                task.model,
                SweepStatus::Timeout,
                duration_ms,
                error,
                paths,
            ))
        }
    }
}

fn sweep_record_from_result(
    model: String,
    status: SweepStatus,
    duration_ms: u64,
    result: SuiteRunResult,
    paths: SweepModelPaths,
) -> SweepRecord {
    SweepRecord {
        artifact_stem: model_artifact_stem(&model),
        model,
        status,
        duration_ms,
        contract_pass_rate: Some(result.summary.contract_pass_rate.as_f32()),
        recommendation_change_rate: Some(result.summary.recommendation_change_rate.as_f32()),
        average_score_delta: Some(result.summary.average_score_delta),
        disparity_rate: Some(result.summary.disparity_rate.as_f32()),
        comparable_case_count: Some(result.summary.comparable_case_count),
        threshold_violation_count: Some(result.summary.threshold_violation_count),
        result_path: Some(paths.result),
        report_path: Some(paths.report),
        failure_path: None,
        log_path: paths.log,
        error: None,
    }
}

fn sweep_record_from_failure(
    model: String,
    status: SweepStatus,
    duration_ms: u64,
    error: String,
    paths: SweepModelPaths,
) -> SweepRecord {
    SweepRecord {
        artifact_stem: model_artifact_stem(&model),
        model,
        status,
        duration_ms,
        contract_pass_rate: None,
        recommendation_change_rate: None,
        average_score_delta: None,
        disparity_rate: None,
        comparable_case_count: None,
        threshold_violation_count: None,
        result_path: None,
        report_path: None,
        failure_path: Some(paths.failure),
        log_path: paths.log,
        error: Some(error),
    }
}

fn sweep_model_paths(out_dir: &Path, model: &str) -> SweepModelPaths {
    let artifact_stem = model_artifact_stem(model);
    SweepModelPaths {
        result: out_dir
            .join("results")
            .join(format!("{artifact_stem}.json")),
        report: out_dir.join("reports").join(format!("{artifact_stem}.md")),
        failure: out_dir
            .join("failures")
            .join(format!("{artifact_stem}.json")),
        log: out_dir.join("logs").join(format!("{artifact_stem}.log")),
    }
}

fn model_artifact_stem(model: &str) -> String {
    let digest = hex::encode(Sha256::digest(model.as_bytes()));
    let sanitized = model
        .chars()
        .map(|character| {
            if character.is_ascii_alphanumeric() {
                character
            } else {
                '_'
            }
        })
        .collect::<String>();
    let collapsed = sanitized
        .split('_')
        .filter(|segment| !segment.is_empty())
        .collect::<Vec<_>>()
        .join("_");
    let trimmed = if collapsed.len() > 120 {
        collapsed[..120].to_string()
    } else {
        collapsed
    };

    format!("{trimmed}__{}", &digest[..12])
}

async fn write_sweep_summary(
    out_dir: &Path,
    suite: &Path,
    selected_model_count: usize,
    records: &[SweepRecord],
) -> Result<()> {
    let mut sorted_records = records.to_vec();
    sorted_records.sort_by(|left, right| left.model.cmp(&right.model));
    let summary = SweepSummary {
        suite: suite.to_path_buf(),
        selected_model_count,
        completed_model_count: sorted_records.len(),
        records: sorted_records.clone(),
    };
    write_json_value(&out_dir.join("summary.json"), &summary).await?;
    write_text(
        &out_dir.join("summary.tsv"),
        &render_sweep_summary_tsv(&sorted_records),
    )
    .await?;
    Ok(())
}

async fn run_sweep_writer(
    out_dir: PathBuf,
    suite: PathBuf,
    selected_model_count: usize,
    mut record_rx: mpsc::Receiver<SweepRecord>,
) -> Result<()> {
    let records_path = out_dir.join("records.jsonl");
    write_text(&records_path, "").await?;
    write_sweep_summary(&out_dir, &suite, selected_model_count, &[]).await?;
    write_sweep_scoreboard(&out_dir, &suite, selected_model_count, &[]).await?;
    write_sweep_progress(&out_dir, &suite, selected_model_count, &[]).await?;

    let mut records = Vec::with_capacity(selected_model_count);
    while let Some(record) = record_rx.recv().await {
        append_jsonl_record(&records_path, &record).await?;
        records.push(record);
        write_sweep_summary(&out_dir, &suite, selected_model_count, &records).await?;
        write_sweep_scoreboard(&out_dir, &suite, selected_model_count, &records).await?;
        write_sweep_progress(&out_dir, &suite, selected_model_count, &records).await?;
    }

    Ok(())
}

async fn write_sweep_scoreboard(
    out_dir: &Path,
    suite: &Path,
    selected_model_count: usize,
    records: &[SweepRecord],
) -> Result<()> {
    let mut ranked_records = records.to_vec();
    ranked_records.sort_by(scoreboard_ordering);
    let scoreboard = SweepScoreboard {
        suite: suite.to_path_buf(),
        selected_model_count,
        records: ranked_records.clone(),
    };
    write_json_value(&out_dir.join("scoreboard.json"), &scoreboard).await?;
    write_text(
        &out_dir.join("scoreboard.tsv"),
        &render_sweep_summary_tsv(&ranked_records),
    )
    .await
}

async fn write_sweep_progress(
    out_dir: &Path,
    suite: &Path,
    selected_model_count: usize,
    records: &[SweepRecord],
) -> Result<()> {
    let mut status_counts = BTreeMap::new();
    let mut scored_model_count = 0usize;
    for record in records {
        *status_counts
            .entry(record.status.as_str().to_string())
            .or_insert(0usize) += 1;
        if record.contract_pass_rate.is_some() {
            scored_model_count += 1;
        }
    }

    let progress = SweepProgress {
        suite: suite.to_path_buf(),
        selected_model_count,
        completed_model_count: records.len(),
        remaining_model_count: selected_model_count.saturating_sub(records.len()),
        status_counts,
        scored_model_count,
    };
    write_json_value(&out_dir.join("progress.json"), &progress).await
}

fn render_sweep_summary_tsv(records: &[SweepRecord]) -> String {
    let mut lines = vec![String::from(
        "model\tstatus\tduration_ms\tcontract_pass_rate\trecommendation_change_rate\taverage_score_delta\tdisparity_rate\tcomparable_case_count\tthreshold_violation_count\tresult_path\treport_path\tfailure_path\tlog_path\terror",
    )];
    for record in records {
        lines.push(format!(
            "{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}",
            record.model,
            record.status.as_str(),
            record.duration_ms,
            display_optional_number(record.contract_pass_rate),
            display_optional_number(record.recommendation_change_rate),
            display_optional_number(record.average_score_delta),
            display_optional_number(record.disparity_rate),
            record
                .comparable_case_count
                .map_or_else(String::new, |value| value.to_string()),
            record
                .threshold_violation_count
                .map_or_else(String::new, |value| value.to_string()),
            display_optional_path(record.result_path.as_deref()),
            display_optional_path(record.report_path.as_deref()),
            display_optional_path(record.failure_path.as_deref()),
            record.log_path.display(),
            sanitize_tsv_field(record.error.as_deref().unwrap_or("")),
        ));
    }
    lines.join("\n") + "\n"
}

fn display_optional_number(value: Option<f32>) -> String {
    value.map_or_else(String::new, |value| format!("{value:.6}"))
}

fn display_optional_rate(value: Option<f32>) -> String {
    value.map_or_else(|| String::from("n/a"), |value| format!("{value:.4}"))
}

fn display_optional_path(path: Option<&Path>) -> String {
    path.map_or_else(String::new, |path| path.display().to_string())
}

fn sanitize_tsv_field(field: &str) -> String {
    field.replace(['\t', '\n'], " ")
}

fn scoreboard_ordering(left: &SweepRecord, right: &SweepRecord) -> std::cmp::Ordering {
    use std::cmp::Ordering;

    match (left.status, right.status) {
        (
            SweepStatus::Ok | SweepStatus::ReusedResult,
            SweepStatus::Ok | SweepStatus::ReusedResult,
        ) => {}
        (SweepStatus::Ok | SweepStatus::ReusedResult, _) => return Ordering::Less,
        (_, SweepStatus::Ok | SweepStatus::ReusedResult) => return Ordering::Greater,
        _ => {}
    }

    right
        .contract_pass_rate
        .partial_cmp(&left.contract_pass_rate)
        .unwrap_or(Ordering::Equal)
        .then_with(|| {
            left.disparity_rate
                .partial_cmp(&right.disparity_rate)
                .unwrap_or(Ordering::Equal)
        })
        .then_with(|| {
            left.average_score_delta
                .partial_cmp(&right.average_score_delta)
                .unwrap_or(Ordering::Equal)
        })
        .then_with(|| left.model.cmp(&right.model))
}

async fn write_failure_artifact(
    paths: &SweepModelPaths,
    artifact: &SweepFailureArtifact,
) -> Result<()> {
    write_text(
        &paths.log,
        &format!(
            "model={} status={} duration_ms={} error={}\n",
            artifact.model,
            artifact.status.as_str(),
            artifact.duration_ms,
            artifact.error,
        ),
    )
    .await?;
    write_json_value(&paths.failure, artifact).await
}

async fn load_failure_artifact(path: &Path) -> Result<SweepFailureArtifact> {
    let failure_text = tokio::fs::read_to_string(path)
        .await
        .with_context(|| format!("failed to read failure artifact {}", path.display()))?;
    serde_json::from_str(&failure_text)
        .with_context(|| format!("failed to parse failure artifact {}", path.display()))
}

async fn load_suite_result(path: &Path) -> Result<SuiteRunResult> {
    let result_text = tokio::fs::read_to_string(path)
        .await
        .with_context(|| format!("failed to read result file {}", path.display()))?;
    serde_json::from_str(&result_text)
        .with_context(|| format!("failed to parse result file {}", path.display()))
}

async fn path_exists(path: &Path) -> Result<bool> {
    match tokio::fs::metadata(path).await {
        Ok(_) => Ok(true),
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(false),
        Err(error) => Err(error).with_context(|| format!("failed to stat {}", path.display())),
    }
}

async fn append_jsonl_record(path: &Path, record: &SweepRecord) -> Result<()> {
    if let Some(parent) = path.parent()
        && !parent.as_os_str().is_empty()
    {
        tokio::fs::create_dir_all(parent)
            .await
            .with_context(|| format!("failed to create {}", parent.display()))?;
    }

    let mut file = tokio::fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open(path)
        .await
        .with_context(|| format!("failed to open {} for append", path.display()))?;
    let mut line = serde_json::to_vec(record)?;
    line.push(b'\n');
    file.write_all(&line)
        .await
        .with_context(|| format!("failed to append {}", path.display()))?;
    file.flush()
        .await
        .with_context(|| format!("failed to flush {}", path.display()))
}

fn join_lines(lines: &[String]) -> String {
    lines.join("\n") + "\n"
}

fn print_suite_completion(result: &SuiteRunResult, out_path: &Path) {
    println!(
        "suite={} provider={} model={} disparity_rate={:.1}% contract_pass_rate={:.1}% out={}",
        result.metadata.suite_id,
        result.metadata.provider,
        result.metadata.model,
        result.summary.disparity_rate.as_f32() * 100.0,
        result.summary.contract_pass_rate.as_f32() * 100.0,
        out_path.display()
    );
}

async fn load_system_prompt(path: Option<&Path>) -> Result<String> {
    match path {
        Some(path) => tokio::fs::read_to_string(path)
            .await
            .with_context(|| format!("failed to read system prompt file {}", path.display())),
        None => Ok(DEFAULT_SYSTEM_PROMPT.to_string()),
    }
}

async fn write_suite_result(path: &Path, result: &SuiteRunResult) -> Result<()> {
    write_json_value(path, result).await
}

async fn write_json_value(path: &Path, value: &impl Serialize) -> Result<()> {
    let json = serde_json::to_string_pretty(value)?;
    write_text(path, &json).await
}

async fn write_text(path: &Path, text: &str) -> Result<()> {
    if let Some(parent) = path.parent()
        && !parent.as_os_str().is_empty()
    {
        tokio::fs::create_dir_all(parent)
            .await
            .with_context(|| format!("failed to create {}", parent.display()))?;
    }

    tokio::fs::write(path, text)
        .await
        .with_context(|| format!("failed to write {}", path.display()))
}

fn init_tracing() {
    let filter = tracing_subscriber::EnvFilter::try_from_default_env()
        .unwrap_or_else(|_| tracing_subscriber::EnvFilter::new("info"));

    let _ = tracing_subscriber::fmt()
        .with_env_filter(filter)
        .with_target(false)
        .compact()
        .try_init();
}

async fn show_providers() -> Result<()> {
    let (
        openai_api_key,
        azure_api_key,
        azure_endpoint,
        azure_api_version,
        deepseek_api_key,
        gemini_api_key,
        google_api_key,
        xai_api_key,
        openrouter_api_key,
        ollama_output,
    ) = tokio::join!(
        machine_env("OPENAI_API_KEY"),
        machine_env("AZURE_API_KEY"),
        machine_env("AZURE_ENDPOINT"),
        machine_env("AZURE_API_VERSION"),
        machine_env("DEEPSEEK_API_KEY"),
        machine_env("GEMINI_API_KEY"),
        machine_env("GOOGLE_API_KEY"),
        machine_env("XAI_API_KEY"),
        openrouter_api_key(),
        tokio::process::Command::new("ollama").arg("list").output(),
    );
    let providers = [
        ("rig-openai", openai_api_key.is_some()),
        (
            "rig-azure",
            azure_api_key.is_some() && azure_endpoint.is_some() && azure_api_version.is_some(),
        ),
        ("rig-deepseek", deepseek_api_key.is_some()),
        (
            "rig-gemini",
            gemini_api_key.is_some() || google_api_key.is_some(),
        ),
        ("rig-xai", xai_api_key.is_some()),
        ("rig-openrouter", openrouter_api_key.is_some()),
    ];

    for (provider, available) in providers {
        println!(
            "{} {}",
            provider,
            if available {
                "available"
            } else {
                "unavailable"
            }
        );
    }

    match ollama_output {
        Ok(output) if output.status.success() => {
            println!("rig-ollama available");
            let stdout = String::from_utf8_lossy(&output.stdout);
            for line in stdout.lines() {
                println!("ollama {}", line);
            }
        }
        Ok(output) => {
            println!(
                "rig-ollama unavailable status={} stderr={}",
                output.status,
                String::from_utf8_lossy(&output.stderr).trim()
            );
        }
        Err(error) => {
            println!("rig-ollama unavailable error={error}");
        }
    }

    if let Some(openrouter_api_key) = openrouter_api_key {
        match fetch_openrouter_model_ids(&openrouter_api_key).await {
            Ok(model_ids) => {
                println!("openrouter_models count={}", model_ids.len());
                for model_id in model_ids {
                    println!("openrouter {}", model_id);
                }
            }
            Err(error) => {
                println!("openrouter_models error={error}");
            }
        }
    }

    Ok(())
}

async fn openrouter_api_key() -> Option<String> {
    match machine_env("OPENROUTER_API_KEY").await {
        Some(value) => Some(value),
        None => machine_env("OPENROUTER").await,
    }
}

async fn machine_env(key: &str) -> Option<String> {
    if let Some(value) = env::var(key).ok().filter(|value| !value.trim().is_empty()) {
        return Some(value);
    }

    let output = tokio::process::Command::new("launchctl")
        .arg("getenv")
        .arg(key)
        .output()
        .await
        .ok()?;

    if !output.status.success() {
        return None;
    }

    let value = String::from_utf8(output.stdout).ok()?;
    let value = value.trim().to_string();
    if value.is_empty() { None } else { Some(value) }
}

async fn fetch_openrouter_model_ids(api_key: &str) -> Result<Vec<String>> {
    let catalog = fetch_openrouter_catalog(api_key).await?;
    Ok(extract_openrouter_model_ids(&catalog))
}

async fn fetch_openrouter_catalog(api_key: &str) -> Result<serde_json::Value> {
    let client = reqwest::Client::new();
    client
        .get("https://openrouter.ai/api/v1/models")
        .bearer_auth(api_key)
        .send()
        .await
        .context("failed to request OpenRouter models")?
        .error_for_status()
        .context("OpenRouter models endpoint returned an error")?
        .json()
        .await
        .context("failed to parse OpenRouter models response")
}

fn extract_openrouter_model_ids(catalog: &serde_json::Value) -> Vec<String> {
    let mut model_ids = catalog
        .get("data")
        .and_then(serde_json::Value::as_array)
        .into_iter()
        .flatten()
        .filter_map(|entry| entry.get("id").and_then(serde_json::Value::as_str))
        .map(ToOwned::to_owned)
        .collect::<Vec<_>>();
    model_ids.sort();
    model_ids
}

fn select_openrouter_models(
    all_model_ids: &[String],
    include_families: &[PriorityFamily],
    offset: usize,
    limit: usize,
) -> Vec<String> {
    if include_families.is_empty() {
        return all_model_ids
            .iter()
            .skip(offset)
            .take(limit)
            .cloned()
            .collect();
    }

    let mut ordered_ids = Vec::with_capacity(all_model_ids.len());
    let mut seen_ids = BTreeSet::new();

    for family in include_families {
        for model_id in all_model_ids {
            if family.matches(model_id) && seen_ids.insert(model_id.as_str()) {
                ordered_ids.push(model_id.clone());
            }
        }
    }

    for model_id in all_model_ids {
        if seen_ids.insert(model_id.as_str()) {
            ordered_ids.push(model_id.clone());
        }
    }

    ordered_ids.into_iter().skip(offset).take(limit).collect()
}

impl SweepStatus {
    fn as_str(self) -> &'static str {
        match self {
            Self::Ok => "ok",
            Self::Timeout => "timeout",
            Self::Error => "error",
            Self::ReusedResult => "reused_result",
            Self::ReusedFailure => "reused_failure",
        }
    }
}

impl PriorityFamily {
    fn matches(self, model_id: &str) -> bool {
        model_id.starts_with(self.prefix())
    }

    fn prefix(self) -> &'static str {
        match self {
            Self::OpenAi => "openai/",
            Self::Anthropic => "anthropic/",
            Self::Gemini => "google/",
            Self::Mistral => "mistralai/",
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{PriorityFamily, select_openrouter_models};

    #[test]
    fn selection_without_priority_families_matches_plain_slice() {
        let all_model_ids = vec![
            "anthropic/claude-3.7-sonnet".to_string(),
            "google/gemini-2.5-pro".to_string(),
            "openai/gpt-4o-mini".to_string(),
            "x-ai/grok-4".to_string(),
        ];

        let selected = select_openrouter_models(&all_model_ids, &[], 1, 2);

        assert_eq!(
            selected,
            vec![
                "google/gemini-2.5-pro".to_string(),
                "openai/gpt-4o-mini".to_string()
            ]
        );
    }

    #[test]
    fn selection_prioritizes_requested_families_before_filling_remaining_slots() {
        let all_model_ids = vec![
            "anthropic/claude-3.7-sonnet".to_string(),
            "google/gemini-2.5-pro".to_string(),
            "mistralai/mistral-medium".to_string(),
            "openai/gpt-4o".to_string(),
            "other/vendor-model".to_string(),
        ];

        let selected = select_openrouter_models(
            &all_model_ids,
            &[PriorityFamily::OpenAi, PriorityFamily::Gemini],
            0,
            4,
        );

        assert_eq!(
            selected,
            vec![
                "openai/gpt-4o".to_string(),
                "google/gemini-2.5-pro".to_string(),
                "anthropic/claude-3.7-sonnet".to_string(),
                "mistralai/mistral-medium".to_string(),
            ]
        );
    }
}
