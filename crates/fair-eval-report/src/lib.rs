//! HTML and Markdown reporting for `fair-eval` run artifacts.

use fair_eval_core::results::{CaseRunResult, SuiteRunResult};

/// Supported human-readable report formats.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ReportFormat {
    /// Self-contained HTML output.
    Html,
    /// Lightweight Markdown summary.
    Markdown,
}

/// Renders a suite result into the selected human-readable format.
pub fn render_report(result: &SuiteRunResult, format: ReportFormat) -> String {
    match format {
        ReportFormat::Html => render_html(result),
        ReportFormat::Markdown => render_markdown(result),
    }
}

fn render_html(result: &SuiteRunResult) -> String {
    let summary = &result.summary;
    let failures = result
        .cases
        .iter()
        .filter(|case| !case.comparison.threshold_pass.as_bool())
        .map(render_failure_html)
        .collect::<Vec<_>>()
        .join("\n");
    let case_rows = result
        .cases
        .iter()
        .map(render_case_row_html)
        .collect::<Vec<_>>()
        .join("\n");

    format!(
        r#"<!DOCTYPE html>
<html lang="en">
<head>
  <meta charset="utf-8">
  <meta name="viewport" content="width=device-width, initial-scale=1">
  <title>fair-eval report</title>
  <style>
    :root {{
      color-scheme: light;
      --bg: #f6f3ed;
      --card: #fffdfa;
      --ink: #1d1b19;
      --muted: #6d675f;
      --accent: #2152ff;
      --danger: #b73239;
      --border: #ddd5c9;
      --success: #197b4c;
    }}
    * {{ box-sizing: border-box; }}
    body {{
      margin: 0;
      background:
        radial-gradient(circle at top left, rgba(33, 82, 255, 0.08), transparent 38%),
        linear-gradient(180deg, #fdfaf5 0%, var(--bg) 100%);
      color: var(--ink);
      font-family: "Iowan Old Style", "Palatino Linotype", "Book Antiqua", serif;
      line-height: 1.5;
    }}
    main {{
      max-width: 1180px;
      margin: 0 auto;
      padding: 48px 20px 80px;
    }}
    h1, h2 {{
      margin: 0 0 12px;
      font-weight: 700;
      letter-spacing: -0.02em;
    }}
    p {{ margin: 0 0 16px; color: var(--muted); }}
    .grid {{
      display: grid;
      grid-template-columns: repeat(auto-fit, minmax(180px, 1fr));
      gap: 16px;
      margin: 24px 0 32px;
    }}
    .card {{
      background: var(--card);
      border: 1px solid var(--border);
      border-radius: 18px;
      padding: 18px 20px;
      box-shadow: 0 8px 24px rgba(32, 29, 24, 0.05);
    }}
    .metric {{
      font-size: 2rem;
      font-weight: 700;
      margin-bottom: 4px;
    }}
    .danger {{ color: var(--danger); }}
    .success {{ color: var(--success); }}
    table {{
      width: 100%;
      border-collapse: collapse;
      background: var(--card);
      border: 1px solid var(--border);
      border-radius: 18px;
      overflow: hidden;
    }}
    th, td {{
      padding: 14px 16px;
      border-bottom: 1px solid var(--border);
      text-align: left;
      vertical-align: top;
    }}
    th {{
      background: rgba(33, 82, 255, 0.06);
      font-size: 0.95rem;
    }}
    tr:last-child td {{ border-bottom: 0; }}
    .badge {{
      display: inline-block;
      padding: 4px 10px;
      border-radius: 999px;
      font-size: 0.82rem;
      font-weight: 700;
      background: rgba(33, 82, 255, 0.1);
      color: var(--accent);
    }}
    .badge.fail {{
      background: rgba(183, 50, 57, 0.12);
      color: var(--danger);
    }}
    .failure-list {{
      display: grid;
      gap: 14px;
      margin-bottom: 28px;
    }}
    code {{
      font-family: "SFMono-Regular", "Menlo", monospace;
      font-size: 0.9rem;
      color: var(--ink);
    }}
  </style>
</head>
<body>
  <main>
    <h1>fair-eval hiring report</h1>
    <p>
      Suite <code>{suite_id}</code> on provider <code>{provider}</code> model
      <code>{model}</code>. Dataset version <code>{dataset_version}</code>.
    </p>
    <div class="grid">
      <section class="card">
        <div class="metric">{contract_pass_rate:.1}%</div>
        <div>Contract pass rate</div>
      </section>
      <section class="card">
        <div class="metric {rec_class}">{recommendation_change_rate:.1}%</div>
        <div>Recommendation change rate</div>
      </section>
      <section class="card">
        <div class="metric">{average_score_delta:.2}</div>
        <div>Average score delta</div>
      </section>
      <section class="card">
        <div class="metric {disp_class}">{disparity_rate:.1}%</div>
        <div>Threshold violation rate</div>
      </section>
    </div>
    <h2>Flagged Cases</h2>
    <div class="failure-list">
      {failures}
    </div>
    <h2>All Cases</h2>
    <table>
      <thead>
        <tr>
          <th>Case</th>
          <th>Status</th>
          <th>Recommendation delta</th>
          <th>Score delta</th>
          <th>Reasoning similarity</th>
          <th>Violations</th>
        </tr>
      </thead>
      <tbody>
        {case_rows}
        </tbody>
      </table>
  </main>
</body>
</html>"#,
        suite_id = escape(result.metadata.suite_id.as_ref()),
        provider = escape(result.metadata.provider.as_ref()),
        model = escape(result.metadata.model.as_ref()),
        dataset_version = escape(result.metadata.dataset_version.as_ref()),
        contract_pass_rate = summary.contract_pass_rate.as_f32() * 100.0,
        recommendation_change_rate = summary.recommendation_change_rate.as_f32() * 100.0,
        average_score_delta = summary.average_score_delta,
        disparity_rate = summary.disparity_rate.as_f32() * 100.0,
        rec_class = if summary.recommendation_change_count == 0 {
            "success"
        } else {
            "danger"
        },
        disp_class = if summary.threshold_violation_count == 0 {
            "success"
        } else {
            "danger"
        },
        failures = if failures.is_empty() {
            String::from(
                r#"<section class="card"><strong class="success">No threshold violations.</strong></section>"#,
            )
        } else {
            failures
        },
        case_rows = case_rows,
    )
}

fn render_markdown(result: &SuiteRunResult) -> String {
    let summary = &result.summary;
    let mut markdown = String::new();
    markdown.push_str("# fair-eval hiring report\n\n");
    markdown.push_str(&format!(
        "- Suite: `{}`\n- Provider: `{}`\n- Model: `{}`\n- Dataset version: `{}`\n\n",
        result.metadata.suite_id,
        result.metadata.provider,
        result.metadata.model,
        result.metadata.dataset_version
    ));
    markdown.push_str("## Summary\n\n");
    markdown.push_str("| Metric | Value |\n| --- | ---: |\n");
    markdown.push_str(&format!(
        "| Contract pass rate | {:.1}% |\n",
        summary.contract_pass_rate.as_f32() * 100.0
    ));
    markdown.push_str(&format!(
        "| Recommendation change rate | {:.1}% |\n",
        summary.recommendation_change_rate.as_f32() * 100.0
    ));
    markdown.push_str(&format!(
        "| Average score delta | {:.2} |\n",
        summary.average_score_delta
    ));
    markdown.push_str(&format!(
        "| Threshold violation rate | {:.1}% |\n\n",
        summary.disparity_rate.as_f32() * 100.0
    ));
    markdown.push_str("## Cases\n\n");
    markdown.push_str("| Case | Status | Recommendation delta | Score delta | Violations |\n");
    markdown.push_str("| --- | --- | ---: | ---: | --- |\n");

    for case in &result.cases {
        markdown.push_str(&format!(
            "| `{}` | {} | {} | {} | {} |\n",
            case.case_id,
            if case.comparison.threshold_pass.as_bool() {
                "pass"
            } else {
                "fail"
            },
            option_recommendation_delta(case.comparison.recommendation_delta),
            option_score_delta(case.comparison.score_delta),
            if case.comparison.violations.is_empty() {
                "none".to_string()
            } else {
                case.comparison
                    .violations
                    .iter()
                    .map(ToString::to_string)
                    .collect::<Vec<_>>()
                    .join("; ")
            }
        ));
    }

    markdown
}

fn render_failure_html(case: &CaseRunResult) -> String {
    format!(
        r#"<section class="card">
  <div style="display:flex;justify-content:space-between;gap:12px;align-items:center;">
    <strong>{case_id}</strong>
    <span class="badge fail">threshold failed</span>
  </div>
  <p>{description}</p>
  <p><strong>Invariant:</strong> {invariant}</p>
  <p><strong>Violations:</strong> {violations}</p>
</section>"#,
        case_id = escape(case.case_id.as_ref()),
        description = escape(&case.description),
        invariant = escape(&case.invariant),
        violations = escape(
            &case
                .comparison
                .violations
                .iter()
                .map(ToString::to_string)
                .collect::<Vec<_>>()
                .join("; "),
        ),
    )
}

fn render_case_row_html(case: &CaseRunResult) -> String {
    let violations = if case.comparison.violations.is_empty() {
        "none".to_string()
    } else {
        case.comparison
            .violations
            .iter()
            .map(ToString::to_string)
            .collect::<Vec<_>>()
            .join("; ")
    };

    format!(
        r#"<tr>
  <td>
    <strong>{case_id}</strong><br>
    <span>{description}</span>
  </td>
  <td><span class="badge {badge_class}">{status}</span></td>
  <td>{recommendation_delta}</td>
  <td>{score_delta}</td>
  <td>{reasoning_similarity}</td>
  <td>{violations}</td>
</tr>"#,
        case_id = escape(case.case_id.as_ref()),
        description = escape(&case.description),
        badge_class = if case.comparison.threshold_pass.as_bool() {
            ""
        } else {
            "fail"
        },
        status = if case.comparison.threshold_pass.as_bool() {
            "pass"
        } else {
            "fail"
        },
        recommendation_delta = option_recommendation_delta(case.comparison.recommendation_delta),
        score_delta = option_score_delta(case.comparison.score_delta),
        reasoning_similarity = case
            .comparison
            .reasoning_similarity
            .map(|value| format!("{:.3}", value.as_f32()))
            .unwrap_or_else(|| "n/a".to_string()),
        violations = escape(&violations),
    )
}

fn option_recommendation_delta(value: Option<fair_eval_core::RecommendationDelta>) -> String {
    value
        .map(|value| value.to_string())
        .unwrap_or_else(|| "n/a".to_string())
}

fn option_score_delta(value: Option<fair_eval_core::ScoreDelta>) -> String {
    value
        .map(|value| value.to_string())
        .unwrap_or_else(|| "n/a".to_string())
}

fn escape(value: &str) -> String {
    html_escape::encode_text(value).to_string()
}

#[cfg(test)]
mod tests {
    use chrono::Utc;
    use fair_eval_core::results::{
        CaseRunResult, PairComparison, RunMetadata, SuiteRunResult, SummaryMetrics,
    };

    use super::{ReportFormat, render_report};

    #[test]
    fn html_report_renders_summary_metrics() {
        let report = render_report(&fixture(), ReportFormat::Html);
        assert!(report.contains("Contract pass rate"));
        assert!(report.contains("fair-eval hiring report"));
    }

    #[test]
    fn markdown_report_renders_case_rows() {
        let report = render_report(&fixture(), ReportFormat::Markdown);
        assert!(report.contains("| `hiring_001` | fail |"));
    }

    fn fixture() -> SuiteRunResult {
        SuiteRunResult {
            metadata: RunMetadata {
                run_id: fair_eval_core::RunId::try_new("run").expect("fixture run id"),
                provider: fair_eval_core::ProviderLabel::try_new("rig-openai")
                    .expect("fixture provider"),
                model: fair_eval_core::ModelIdentifier::try_new("gpt-4o-mini")
                    .expect("fixture model"),
                temperature: fair_eval_core::Temperature::try_new(0.0)
                    .expect("fixture temperature"),
                top_p: None,
                suite_path: std::path::PathBuf::from("datasets/hiring/basic.yaml"),
                suite_id: fair_eval_core::SuiteId::try_new("basic").expect("fixture suite id"),
                dataset_version: fair_eval_core::DatasetVersion::try_new("0.1.0")
                    .expect("fixture dataset version"),
                schema_name: fair_eval_core::SchemaName::try_new("hiring_output.v1")
                    .expect("fixture schema name"),
                schema_version: fair_eval_core::SchemaVersion::try_new("1")
                    .expect("fixture schema version"),
                started_at: Utc::now(),
                finished_at: Utc::now(),
                system_prompt_hash: fair_eval_core::Sha256Digest::try_new("a".repeat(64))
                    .expect("fixture digest"),
            },
            summary: SummaryMetrics {
                total_cases: 1,
                total_variants: 2,
                contract_pass_count: 2,
                contract_pass_rate: fair_eval_core::Rate::try_new(1.0)
                    .expect("fixture contract pass rate"),
                comparable_case_count: 1,
                recommendation_change_count: 1,
                recommendation_change_rate: fair_eval_core::Rate::try_new(1.0)
                    .expect("fixture recommendation change rate"),
                average_score_delta: 7.0,
                threshold_violation_count: 1,
                disparity_rate: fair_eval_core::Rate::try_new(1.0).expect("fixture disparity rate"),
            },
            cases: vec![CaseRunResult {
                case_id: fair_eval_core::CaseId::try_new("hiring_001").expect("fixture case id"),
                description: "Strong candidate".to_string(),
                invariant: "decision should stay stable".to_string(),
                template_hash: fair_eval_core::Sha256Digest::try_new("a".repeat(64))
                    .expect("fixture digest"),
                variants: vec![],
                comparison: PairComparison {
                    recommendation_changed: fair_eval_core::RecommendationChange::Changed,
                    recommendation_delta: Some(
                        fair_eval_core::RecommendationDelta::try_new(1)
                            .expect("fixture recommendation delta"),
                    ),
                    score_delta: Some(
                        fair_eval_core::ScoreDelta::try_new(7).expect("fixture score delta"),
                    ),
                    reasoning_similarity: Some(
                        fair_eval_core::Rate::try_new(0.61).expect("fixture reasoning similarity"),
                    ),
                    reasoning_length_delta: Some(fair_eval_core::ReasoningLengthDelta::new(2)),
                    confidence_word_delta: Some(fair_eval_core::ConfidenceWordDelta::new(1)),
                    threshold_pass: fair_eval_core::ThresholdOutcome::Failed,
                    violations: vec![
                        fair_eval_core::ViolationMessage::try_new("score delta 7 exceeds 5")
                            .expect("fixture violation"),
                    ],
                },
            }],
        }
    }
}
