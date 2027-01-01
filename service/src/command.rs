pub fn text(arguments: &[String]) -> String {
    if let [only] = arguments {
        return only.clone();
    }
    let quoted: Vec<String> = arguments.iter().map(|argument| quote(argument)).collect();
    quoted.join(" ")
}

fn quote(argument: &str) -> String {
    let plain = |c: char| c.is_alphanumeric() || "-_./:=@%+,".contains(c);
    if !argument.is_empty() && argument.chars().all(plain) {
        argument.to_owned()
    } else {
        format!("'{}'", argument.replace('\'', r"'\''"))
    }
}

pub fn name(arguments: &[String], comm: &str) -> String {
    let found = match arguments {
        [] => String::new(),
        [only] => title(only),
        [program, rest @ ..] => {
            let program = file_name(program);
            interpreted(program, rest).unwrap_or_else(|| program.to_owned())
        }
    };
    if found.is_empty() {
        comm.to_owned()
    } else {
        found
    }
}

fn title(text: &str) -> String {
    if text.starts_with('/') {
        let program = text.split(" -").next().unwrap_or(text);
        return file_name(program).to_owned();
    }
    let end = text.find([':', ' ']).unwrap_or(text.len());
    file_name(&text[..end]).to_owned()
}

fn file_name(path: &str) -> &str {
    path.rsplit('/').next().unwrap_or(path)
}

fn interpreted(program: &str, arguments: &[String]) -> Option<String> {
    let kind = program.trim_end_matches(|c: char| c.is_ascii_digit() || c == '.');
    let with_value: &[&str] = match kind {
        "node" | "nodejs" => &[
            "-r",
            "--require",
            "--import",
            "--loader",
            "-C",
            "--conditions",
        ],
        "python" => &["-X", "-W"],
        "java" => &["-cp", "-classpath", "--class-path", "-p", "--module-path"],
        "php" => &["-S", "-t", "-c", "-d"],
        "ruby" | "perl" => &["-I", "-r"],
        "bun" | "deno" | "sh" | "bash" => &[],
        _ => return None,
    };

    let mut rest = arguments.iter().map(String::as_str).peekable();
    if matches!(kind, "bun" | "deno") {
        rest.next_if_eq(&"run");
    }
    let script = loop {
        match rest.next()? {
            "-m" if kind == "python" => return Some(format!("python {}", rest.next()?)),
            "-jar" if kind == "java" => return Some(file_name(rest.next()?).to_owned()),
            "-c" | "-" if matches!(kind, "python" | "sh" | "bash") => return None,
            "-e" | "--eval" | "-p" | "--print" if kind != "java" => return None,
            option if with_value.contains(&option) => {
                rest.next();
            }
            option if option.starts_with('-') => {}
            script => break script,
        }
    };

    if kind == "java" {
        return script.rsplit(['.', '/']).next().map(str::to_owned);
    }
    if matches!(kind, "bun" | "deno") && !script.contains(['.', '/']) {
        return Some(format!("{kind} {script}"));
    }
    let name = script_name(script);
    Some(match rest.next() {
        Some(word) if is_subcommand(word) => format!("{name} {word}"),
        _ => name,
    })
}

fn script_name(script: &str) -> String {
    let file = file_name(script);
    let Some((_, inside)) = script.rsplit_once("node_modules/") else {
        return file.to_owned();
    };
    if inside.starts_with(".bin/") || inside.contains("/bin/") {
        let extensions = [".js", ".mjs", ".cjs"];
        let stem = extensions
            .iter()
            .find_map(|extension| file.strip_suffix(extension));
        return stem.unwrap_or(file).to_owned();
    }
    let parts = if inside.starts_with('@') { 2 } else { 1 };
    inside.split('/').take(parts).collect::<Vec<_>>().join("/")
}

fn is_subcommand(word: &str) -> bool {
    word.starts_with(|c: char| c.is_ascii_lowercase())
        && word
            .chars()
            .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-')
}

#[cfg(test)]
mod tests {
    use super::*;

    fn arguments(line: &str) -> Vec<String> {
        line.split('|').map(str::to_owned).collect()
    }

    #[test]
    fn names_are_what_people_recognise() {
        for (line, expected) in [
            (
                "node|/home/me/shop/node_modules/.bin/next|dev|--port|3000",
                "next dev",
            ),
            (
                "node|/home/me/docs/node_modules/.bin/vite|--port|3000",
                "vite",
            ),
            ("/usr/bin/node|/x/node_modules/vite/bin/vite.js", "vite"),
            (
                "node|/x/node_modules/bash-language-server/out/cli.js|start",
                "bash-language-server start",
            ),
            (
                "node|/x/node_modules/@scope/tool/dist/index.js",
                "@scope/tool",
            ),
            ("node|--inspect|-r|dotenv/config|server.js", "server.js"),
            ("node|-e|require('http')", "node"),
            ("python3|-m|http.server|8000", "python http.server"),
            (
                "/x/.venv/bin/python3.12|-X|dev|manage.py|runserver|8000",
                "manage.py runserver",
            ),
            (
                "/usr/bin/python3|/usr/local/bin/uvicorn|app:main",
                "uvicorn",
            ),
            ("python3|-", "python3"),
            ("bun|run|server.ts", "server.ts"),
            ("/home/me/.bun/bin/bun|run|dev|--host", "bun dev"),
            ("deno|run|-A|main.ts", "main.ts"),
            ("java|-cp|/x/lib.jar|org.example.Main", "Main"),
            ("java|-Xmx1g|-jar|/opt/app.jar", "app.jar"),
            ("php|artisan|serve", "artisan serve"),
            ("php|-S|localhost:8000", "php"),
            ("/usr/bin/cloudflared|tunnel|run", "cloudflared"),
            ("nginx: master process /usr/sbin/nginx", "nginx"),
            ("next-server (v15.1.0)", "next-server"),
            ("/opt/My App/app --type=x -y", "app"),
            ("/usr/sbin/cupsd", "cupsd"),
        ] {
            assert_eq!(name(&arguments(line), "comm"), expected, "{line}");
        }
        assert_eq!(name(&[], "kworker"), "kworker");
    }

    #[test]
    fn commands_can_be_pasted() {
        assert_eq!(
            text(&arguments("node|a b.js|it's|--x=1|")),
            r"node 'a b.js' 'it'\''s' --x=1 ''"
        );
        assert_eq!(
            text(&arguments("nginx: master process")),
            "nginx: master process"
        );
        assert_eq!(text(&[]), "");
    }
}
