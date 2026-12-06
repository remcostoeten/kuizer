use kuizer::diagnostics::{self, DiagnosticsReport, IssueBreakdown};
use kuizer::usage::WalkDiagnostics;

use super::*;

#[derive(Default)]
pub(super) struct Diagnostics {
    inputs: Option<Inputs>,
    pub(super) report: Option<DiagnosticsReport>,
    task: Option<Task<()>>,
}

#[derive(Clone, PartialEq)]
struct Inputs {
    config: Config,
    roots: Vec<PathBuf>,
    walk: Option<WalkDiagnostics>,
    issues: IssueBreakdown,
}

impl Kuizer {
    pub(super) fn refresh_diagnostics(&mut self, cx: &mut Context<Self>) {
        if self.list.tab != Tab::Issues {
            return;
        }
        let Phase::Ready(report) = &self.session.phase else {
            return;
        };
        let issues = IssueBreakdown::from_issues(
            &report.issues,
            &report.trash_issues,
            &report.docker_issues,
            &report.system_issues,
        );
        let fresh = self.diagnostics.inputs.as_ref().is_some_and(|inputs| {
            inputs.config == self.config
                && inputs.roots == report.roots
                && inputs.walk == report.walk_diagnostics
                && inputs.issues == issues
        });
        if fresh {
            return;
        }
        let inputs = Inputs {
            config: self.config.clone(),
            roots: report.roots.clone(),
            walk: report.walk_diagnostics.clone(),
            issues,
        };
        self.diagnostics.inputs = Some(inputs.clone());
        let config_path = self.config_path.clone();
        let collected = cx.background_spawn(async move {
            let mut report = diagnostics::collect(
                &inputs.config,
                config_path.as_deref(),
                &[],
                &inputs.roots,
                inputs.walk,
                inputs.issues,
            );
            report
                .checks
                .extend(diagnostics::root_owned_check(inputs.config.delete.elevate));
            report
        });
        self.diagnostics.task = Some(cx.spawn(async move |this, cx| {
            let report = collected.await;
            this.update(cx, |app, cx| {
                app.diagnostics.report = Some(report);
                app.diagnostics.task = None;
                cx.notify();
            })
            .ok();
        }));
    }
}
