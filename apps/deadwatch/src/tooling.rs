use crate::game::authoring::Content;
mod performance;
use crate::{
    diagnostics::{Benchmark, PerformanceReport},
    game::replay::ReplaySession,
};
pub use performance::performance_command;

pub fn launch_options(
    args: &[String],
) -> Result<(ReplaySession, PerformanceReport, Benchmark), String> {
    let mut session = ReplaySession::default();
    let mut output = None;
    let mut benchmark = Benchmark::default();
    let mut limits = None;
    let mut machine = None;
    let mut arguments = args.iter();
    while let Some(flag) = arguments.next() {
        let value = arguments
            .next()
            .ok_or("Every launch option requires a value")?;
        match flag.as_str() {
            "--record" if !session.active() => session = ReplaySession::record(value.into()),
            "--replay" if !session.active() => session = ReplaySession::load(value.into())?,
            "--perf-report" if output.is_none() => output = Some(value.into()),
            "--perf-machine" if machine.is_none() && !value.trim().is_empty() => {
                machine = Some(value.clone())
            }
            "--perf-limits" if limits.is_none() => {
                let bytes = std::fs::read(value).map_err(|e| format!("{value}: {e}"))?;
                limits = Some(serde_json::from_slice(&bytes).map_err(|e| format!("{value}: {e}"))?);
            }
            "--benchmark" if benchmark.0.is_none() => {
                benchmark = Benchmark::parse(value)?;
            }
            _ => return Err(format!("Unknown or conflicting option: {flag}")),
        }
    }
    if benchmark.0.is_some() && (output.is_none() || session.active()) {
        return Err(
            "Benchmark requires --perf-report and cannot be combined with a recording or replay"
                .into(),
        );
    }
    if limits.is_some() && benchmark.0.is_none() {
        return Err("--perf-limits requires a benchmark with --perf-report".into());
    }
    let mut report = PerformanceReport::with_output(output, env!("REPLAY_BUILD_ID"));
    if machine.is_some() && report.output.is_none() {
        return Err("--perf-machine requires --perf-report".into());
    }
    let environment = survivors_tools::diagnostics::CaptureEnvironment {
        machine: machine.unwrap_or_default(),
        profile: env!("CAPTURE_PROFILE").into(),
        features: [
            ("hot-reload", cfg!(feature = "hot-reload")),
            ("render-timing", cfg!(feature = "render-timing")),
        ]
        .into_iter()
        .filter(|(_, enabled)| *enabled)
        .map(|(name, _)| name.to_owned())
        .collect(),
        ..Default::default()
    };
    report.configure_environment(environment)?;
    if let Some(limits) = limits {
        report.set_limits(limits)?;
    }
    Ok((session, report, benchmark))
}
use std::path::Path;

/// Returns true when the invocation is handled without starting Bevy or opening a window.
pub fn content_command(args: &[String]) -> Result<bool, String> {
    if args.first().is_none_or(|a| a != "content") {
        return Ok(false);
    }
    let usage = "content validate|preview|export|balance <config-dir> [output]\ncontent set <config-dir> <JSON-pointer> <JSON-value> <new-output-dir>";
    let Some(command) = args.get(1) else {
        return Err(usage.into());
    };
    let Some(directory) = args.get(2) else {
        return Err(usage.into());
    };
    let mut content =
        Content::load(Path::new(directory)).map_err(|e| format!("{directory}: {e}"))?;
    match command.as_str() {
        "validate" if args.len() == 3 => println!("Content valid: {directory}"),
        "balance" if args.len() == 3 || args.len() == 4 => {
            let report = crate::game::balance::report(
                &content.gameplay,
                &content.weapons,
                &content.framework,
            );
            let json = serde_json::to_string_pretty(&report).map_err(|e| e.to_string())?;
            if let Some(out) = args.get(3) {
                std::fs::write(out, &json).map_err(|e| format!("{out}: {e}"))?;
                println!("Wrote {out}");
            } else {
                println!("{json}");
            }
        }
        "preview" if args.len() == 3 => println!(
            "{}",
            serde_json::to_string_pretty(&content.preview()).map_err(|e| e.to_string())?
        ),
        "export" if args.len() == 4 => content
            .export_new(Path::new(&args[3]))
            .map_err(|e| e.to_string())?,
        "set" if args.len() == 6 => {
            content.edit(
                &args[3],
                serde_json::from_str(&args[4]).map_err(|e| e.to_string())?,
            )?;
            content
                .export_new(Path::new(&args[5]))
                .map_err(|e| e.to_string())?;
        }
        _ => return Err(usage.into()),
    }
    Ok(true)
}
