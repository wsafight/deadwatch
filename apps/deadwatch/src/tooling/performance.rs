use std::path::Path;
use survivors_tools::diagnostics::{
    baseline::{ComparisonSettings, compare},
    capture::CaptureFile,
};

pub fn performance_command(args: &[String]) -> Result<bool, String> {
    if args.first().is_none_or(|a| a != "perf") {
        return Ok(false);
    }
    if args.len() != 5 || args[1] != "compare" {
        return Err("perf compare <baseline.capture.json> <candidate.capture.json> <comparison-settings.json>".into());
    }
    let baseline = CaptureFile::load(Path::new(&args[2]))?;
    let candidate = CaptureFile::load(Path::new(&args[3]))?;
    let bytes = survivors_tools::content::read_bounded(Path::new(&args[4]), 64 * 1024)
        .map_err(|e| e.to_string())?;
    let settings: ComparisonSettings = serde_json::from_slice(&bytes).map_err(|e| e.to_string())?;
    let comparison = compare(&baseline, &candidate, &settings)?;
    println!(
        "{}",
        serde_json::to_string_pretty(&comparison).map_err(|e| e.to_string())?
    );
    if !comparison.passed {
        return Err("performance regression exceeds comparison limits".into());
    }
    Ok(true)
}
