//! Terminals in containers: the `docker exec` and `kubectl exec` command lines. The programs are
//! optional helpers that the window runs in a terminal; this only works out their arguments.

use crate::model::Settings;

/// The Docker helper program.
pub const DOCKER: &str = "docker";
/// The Kubernetes helper program.
pub const KUBECTL: &str = "kubectl";

/// What runs in the container when the connection sets no command: bash if it is there,
/// otherwise sh.
const DEFAULT_SHELL: [&str; 3] =
    ["sh", "-c", "if command -v bash >/dev/null 2>&1; then exec bash; else exec sh; fi"];

/// `docker exec` into the container named by the connection's host, as its user and in its
/// start folder when set.
pub fn docker_argv(name: &str, settings: &Settings) -> Result<Vec<String>, String> {
    let container = target(name, settings, "container")?;
    let mut argv = words(&[DOCKER, "exec", "-it"]);
    push_option(&mut argv, ("-u", &settings.user));
    push_option(&mut argv, ("-w", &settings.working_dir));
    argv.push(container);
    argv.extend(program(settings));
    Ok(argv)
}

/// `kubectl exec` into the pod named by the connection's host, in its context, namespace and
/// container when set.
pub fn kubectl_argv(name: &str, settings: &Settings) -> Result<Vec<String>, String> {
    let pod = target(name, settings, "pod")?;
    let mut argv = vec![KUBECTL.to_string()];
    push_option(&mut argv, ("--context", &settings.kube_context));
    argv.extend(words(&["exec", "-it"]));
    push_option(&mut argv, ("-n", &settings.namespace));
    push_option(&mut argv, ("-c", &settings.container));
    argv.extend([pod, "--".to_string()]);
    argv.extend(program(settings));
    Ok(argv)
}

fn target(name: &str, settings: &Settings, what: &str) -> Result<String, String> {
    let host = settings.host.as_deref().map(str::trim).filter(|h| !h.is_empty());
    host.map(String::from).ok_or_else(|| format!("\u{201c}{name}\u{201d} doesn't name a {what} (Host)"))
}

/// The connection's command through `sh -c`, or the default shell.
fn program(settings: &Settings) -> Vec<String> {
    match settings.command.as_deref().map(str::trim).filter(|c| !c.is_empty()) {
        Some(command) => words(&["sh", "-c", command]),
        None => words(&DEFAULT_SHELL),
    }
}

fn push_option(argv: &mut Vec<String>, (flag, value): (&str, &Option<String>)) {
    if let Some(value) = value.as_deref().map(str::trim).filter(|v| !v.is_empty()) {
        argv.extend([flag.to_string(), value.to_string()]);
    }
}

fn words(list: &[&str]) -> Vec<String> {
    list.iter().map(|w| w.to_string()).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn with_host(host: &str) -> Settings {
        Settings { host: Some(host.into()), ..Settings::default() }
    }

    #[test]
    fn docker_runs_a_shell_or_the_command() {
        let argv = docker_argv("web", &with_host("web-1")).unwrap();
        assert_eq!(argv[..4], ["docker", "exec", "-it", "web-1"]);
        assert_eq!(argv[4..6], ["sh", "-c"]);
        let own = Settings {
            user: Some("app".into()),
            working_dir: Some("/srv".into()),
            command: Some("top".into()),
            ..with_host("web-1")
        };
        let argv = docker_argv("web", &own).unwrap();
        assert_eq!(argv, ["docker", "exec", "-it", "-u", "app", "-w", "/srv", "web-1", "sh", "-c", "top"]);
    }

    #[test]
    fn kubectl_takes_context_namespace_and_container() {
        let own = Settings {
            kube_context: Some("kind-test".into()),
            namespace: Some("shop".into()),
            container: Some("api".into()),
            command: Some("bash".into()),
            ..with_host("api-7d9")
        };
        let argv = kubectl_argv("api", &own).unwrap();
        let expected = "kubectl --context kind-test exec -it -n shop -c api api-7d9 -- sh -c bash";
        assert_eq!(argv.join(" "), expected);
        assert_eq!(kubectl_argv("api", &with_host("p")).unwrap()[..5], ["kubectl", "exec", "-it", "p", "--"]);
    }

    #[test]
    fn a_missing_target_is_explained() {
        assert!(docker_argv("web", &Settings::default()).unwrap_err().contains("container"));
        assert!(kubectl_argv("api", &with_host(" ")).unwrap_err().contains("pod"));
    }
}
