use fair_eval_core::{EvaluationHarness, HiringSuite};
use fair_eval_rig::{RigProviderKind, RigRunner};

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    let suite = HiringSuite::load_async("datasets/hiring/basic.yaml").await?;
    let runner = RigRunner::builder(RigProviderKind::OpenAi)
        .model("gpt-4o-mini")
        .temperature(0.0)
        .build();
    let harness = EvaluationHarness::builder(runner)?.build();
    let result = harness.evaluate_suite(&suite, "datasets/hiring/basic.yaml").await?;

    println!(
        "cases={} disparity_rate={:.1}%",
        result.summary.total_cases,
        result.summary.disparity_rate.as_f32() * 100.0
    );

    Ok(())
}
