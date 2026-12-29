//! The agent's side of ARCHITECTURE.md §19.3 and the author's command line
//! (features/tooling). There is no application: the files of the scenario
//! are a project in a directory of its own, `ljos mcp` is started on it and
//! `ljos` is run in it. The agent steps of `inspector` speak to it once it
//! is connected. The attributes stay on one line each.

use cucumber::{given, then, when};
use gherkin::Step;
use ljos::build::tier::Tier;

use crate::author::{End, Errors, Given, Log, Packing, Signing};
use crate::value;
use crate::world::LjosWorld;

use super::inspector::unquoted;
use super::{StepResult, docstring};

//
// The agent's side of ARCHITECTURE.md §19.3 and the author's command line
// (features/tooling). There is no application: the files of the scenario
// are a project in a directory of its own, `ljos mcp` is started on it and
// `ljos` is run in it. The agent steps above speak to it once it is
// connected. The attributes stay on one line each.

/// A doc string as the text it stands for: no label, no indent.
fn author_doc(step: &Step) -> Result<String, String> {
    Ok(crate::author::text_of(&docstring(step)?))
}

#[given("the authoring tools are connected")]
fn author_connected(w: &mut LjosWorld) -> StepResult {
    let (author, files) = w.author();
    author.connect(files, "", None)
}

#[given(regex = r#"^the authoring tools are connected with the capabilities "([^"]+)"$"#)]
fn author_connected_with(w: &mut LjosWorld, caps: String) -> StepResult {
    let (author, files) = w.author();
    author.connect(files, &caps, None)
}

#[rustfmt::skip]
#[given(regex = r#"^the authoring tools are connected with the capabilities "([^"]+)" and the features runner "([^"]+)"$"#)]
fn author_connected_with_runner(w: &mut LjosWorld, caps: String, runner: String) -> StepResult {
    let (author, files) = w.author();
    author.connect(files, &caps, Some(&runner))
}

#[given(regex = r#"^the file "([^"]+)" outside the project:$"#)]
fn author_outside_file(w: &mut LjosWorld, name: String, step: &Step) -> StepResult {
    let text = docstring(step)?;
    let (author, files) = w.author();
    author.outside_file(files, &name, &text)
}

#[given(regex = r#"^the project's "([^"]+)" is a link to "([^"]+)" outside the project$"#)]
fn author_link_out(w: &mut LjosWorld, link: String, target: String) -> StepResult {
    let (author, files) = w.author();
    author.link_out(files, &link, &target)
}

#[when("the agent lists the resources")]
fn agent_lists_resources(w: &mut LjosWorld) -> StepResult {
    let (author, files) = w.author();
    author.resources(files)
}

#[when(regex = r#"^the agent asks for the prompt "([^"]+)"$"#)]
fn agent_asks_prompt(w: &mut LjosWorld, name: String) -> StepResult {
    let (author, files) = w.author();
    author.prompt(files, &name, &serde_json::json!({}))
}

#[when(regex = r#"^the agent asks for the prompt "([^"]+)" with:$"#)]
fn agent_asks_prompt_with(w: &mut LjosWorld, name: String, step: &Step) -> StepResult {
    let args = serde_json::from_str(&author_doc(step)?)
        .map_err(|e| format!("the arguments are not JSON: {e}"))?;
    let (author, files) = w.author();
    author.prompt(files, &name, &args)
}

#[given(regex = r#"^the author's desktop setting "([^"]+)" "([^"]+)" is (.+)$"#)]
fn author_desktop_setting(
    w: &mut LjosWorld,
    namespace: String,
    key: String,
    value: String,
) -> StepResult {
    let value = setting(&value)?;
    let (author, files) = w.author();
    author.desktop_setting(files, &namespace, &key, value)
}

/// A desktop setting's value as a scenario writes it: `true`, `false`,
/// `uint32 N` or `"text"`.
fn setting(value: &str) -> Result<crate::author::Setting, String> {
    Ok(match value {
        "true" => crate::author::Setting::Bool(true),
        "false" => crate::author::Setting::Bool(false),
        v => match v.strip_prefix("uint32 ") {
            Some(n) => crate::author::Setting::Uint(
                n.parse().map_err(|_| format!("{n:?} is not a uint32"))?,
            ),
            None => crate::author::Setting::Text(
                v.strip_prefix('"')
                    .and_then(|v| v.strip_suffix('"'))
                    .ok_or_else(|| format!("{v:?} is not \"text\", uint32 N, true or false"))?
                    .to_owned(),
            ),
        },
    })
}

#[when(regex = r#"^the author's desktop says "([^"]+)" "([^"]+)" changed to (.+)$"#)]
fn author_desktop_says(
    w: &mut LjosWorld,
    namespace: String,
    key: String,
    value: String,
) -> StepResult {
    let value = setting(&value)?;
    w.author().0.desktop_says(&namespace, &key, value)
}

#[when(
    regex = r#"^another program on the author's desktop's bus sends the signal "([^"]+)" "([^"]+)"$"#
)]
fn author_desktop_bus_signal(w: &mut LjosWorld, interface: String, member: String) -> StepResult {
    w.author().0.desktop_bus_signal(&interface, &member)
}

#[when("a name on the author's desktop's bus changes hands")]
fn author_desktop_name_changes_hands(w: &mut LjosWorld) -> StepResult {
    w.author().0.desktop_name_changes_hands()
}

#[then("the bus sent the application nothing since the wakes were counted")]
fn author_bus_sent_nothing(w: &mut LjosWorld) -> StepResult {
    let sent = w.author().0.bus_sent();
    match &sent {
        Ok(each) if each.is_empty() => Ok(()),
        _ => Err(crate::wake_cause::said_sent(&sent)),
    }
}

#[then(
    regex = r#"^the bus sent the application only "([^"]+)" for "([^"]+)" "([^"]+)" since the wakes were counted$"#
)]
fn author_bus_sent_only(
    w: &mut LjosWorld,
    name: String,
    namespace: String,
    key: String,
) -> StepResult {
    let sent = w.author().0.bus_sent();
    match &sent {
        Ok(each)
            if each.len() == 1
                && each[0].name() == name
                && each[0].args.first() == Some(&namespace)
                && each[0].args.get(1) == Some(&key) =>
        {
            Ok(())
        }
        _ => Err(format!(
            "not only {name} for {namespace} {key}: {}",
            crate::wake_cause::said_sent(&sent)
        )),
    }
}

#[given(regex = r#"^the author has run "([^"]+)"$"#)]
#[when(regex = r#"^the author runs "([^"]+)"$"#)]
fn author_runs(w: &mut LjosWorld, line: String) -> StepResult {
    let (author, files) = w.author_acts();
    author.run(files, &line)
}

// A command caught half way through what it does to the project's files
// (features/tooling/migrate-interrupted.feature).
#[when(
    regex = r#"^the author runs "([^"]+)" and saves the file "([^"]+)" as soon as "([^"]+)" is there:$"#
)]
fn author_runs_and_saves(
    w: &mut LjosWorld,
    line: String,
    name: String,
    once: String,
    step: &Step,
) -> StepResult {
    let source = docstring(step)?;
    let (author, files) = w.author_acts();
    author.run_and_save(files, &line, &once, (&name, &source))?;
    w.stage(&name, &source);
    Ok(())
}

#[given(regex = r#"^the author saves the file "([^"]+)" as soon as it is read next:$"#)]
fn author_saves_once_read(w: &mut LjosWorld, name: String, step: &Step) -> StepResult {
    let source = docstring(step)?;
    let (author, files) = w.author_acts();
    author.save_once_read(files, &name, &source)?;
    w.stage(&name, &source);
    Ok(())
}

#[when(
    regex = r#"^the author runs "([^"]+)" and ends it with (SIGINT|SIGKILL) as soon as the file "([^"]+)" has changed$"#
)]
fn author_runs_and_ends(
    w: &mut LjosWorld,
    line: String,
    signal: String,
    name: String,
) -> StepResult {
    let end = match signal.as_str() {
        "SIGINT" => End::Interrupt,
        _ => End::Kill,
    };
    let (author, files) = w.author_acts();
    author.run_and_end(files, &line, &name, end)
}

#[then("the project holds the files as they were given, and no others")]
fn project_holds_what_was_given(w: &mut LjosWorld) -> StepResult {
    let (author, files) = w.author_acts();
    author.holds_what_was_given(files)
}

#[then(regex = r#"^the project has no file whose name ends in "([^"]+)"$"#)]
fn project_has_none_ending(w: &mut LjosWorld, end: String) -> StepResult {
    let (author, files) = w.author_acts();
    author.has_none_ending(files, &end)
}

// A task of the repository's `mise-tasks/`, run on the scenario's project
// as a checkout of its own (features/tooling/mcp-build.feature).
#[when(regex = r#"^the author runs "(mise-tasks/[^"]+)" in "([^"]+)"$"#)]
fn author_runs_in(w: &mut LjosWorld, line: String, dir: String) -> StepResult {
    let (author, files) = w.author_acts();
    author.run_within(files, &line, &dir)
}

#[given(regex = r#"^the author's environment has "([^"]+)" set to "([^"]*)"$"#)]
fn author_env_set(w: &mut LjosWorld, name: String, value: String) -> StepResult {
    let (author, files) = w.author();
    author.set_env(files, &name, Some(&value))
}

#[given(regex = r#"^the author's environment has no "([^"]+)"$"#)]
fn author_env_unset(w: &mut LjosWorld, name: String) -> StepResult {
    let (author, files) = w.author();
    author.set_env(files, &name, None)
}

// What `mise run features:changed` gives the suite, said so that the
// scenario sees it however the suite was started (CI runs it without mise).
#[given(regex = r#"^the scenarios are run by the mise task "([^"]+)", started in "([^"]+)"$"#)]
fn suite_run_by_mise_task(w: &mut LjosWorld, task: String, dir: String) -> StepResult {
    let (author, files) = w.author();
    author.run_by_mise_task(files, &task, &dir)
}

#[given(regex = r#"^that task was given "([^"]*)" for its argument "([^"]+)"$"#)]
fn suite_task_given(w: &mut LjosWorld, value: String, name: String) -> StepResult {
    let (author, files) = w.author();
    author.suite_task_given(files, &name, &value)
}

#[rustfmt::skip]
#[given(regex = r#"^the directory "([^"]+)" has a link to each program on the runner's PATH but "([^"]+)"$"#)]
fn author_path_without(w: &mut LjosWorld, dir: String, left_out: String) -> StepResult {
    let (author, files) = w.author();
    author.path_without(files, &dir, &[left_out.as_str()])
}

#[given(regex = r#"^the project is a git checkout with the linked worktree "([^"]+)"$"#)]
fn project_git_checkout(w: &mut LjosWorld, worktree: String) -> StepResult {
    let (author, files) = w.author();
    author.git_checkout(files, &worktree)
}

#[then(regex = r#"^the project has no "([^"]+)"$"#)]
fn project_has_none(w: &mut LjosWorld, name: String) -> StepResult {
    let (author, files) = w.author();
    author.has_none(files, &name)
}

// The application is left running, and the scenario's agent speaks to
// the inspector it names on its errors, as a parent process finds it.
#[when(regex = r#"^the author starts "([^"]+)"$"#)]
fn author_starts(w: &mut LjosWorld, line: String) -> StepResult {
    let (author, files) = w.author_acts();
    author.start(files, &line)
}

// A parent of the scenario's own: a program that dies says nothing, and
// what is under test is that its child notices.
#[when(regex = r#"^a program starts "([^"]+)" as its child$"#)]
fn program_starts_child(w: &mut LjosWorld, line: String) -> StepResult {
    let (author, files) = w.author();
    author.start_under_program(files, &line)
}

#[when("that program is killed")]
fn program_is_killed(w: &mut LjosWorld) -> StepResult {
    w.author().0.kill_program()
}

#[then("its child ends")]
fn child_ends(w: &mut LjosWorld) -> StepResult {
    w.author().0.child_ends()
}

#[then("its child goes on running")]
fn child_goes_on(w: &mut LjosWorld) -> StepResult {
    w.author().0.child_goes_on()
}

// The inspector's rate (ARCHITECTURE.md §19.7), counted by a client that
// speaks plain HTTP so that a refusal is not asked again.
#[rustfmt::skip]
#[when(regex = r"^a client makes (\d+) calls to the started application's inspector within one second$")]
fn client_makes_calls(w: &mut LjosWorld, count: usize) -> StepResult {
    w.author().0.call_inspector(count)
}

// A client with a pool of connections, as an agent's is, keeps one between
// calls (ARCHITECTURE.md §19.7).
#[when("a client calls the started application's inspector on a connection it keeps open")]
fn client_calls_and_stays(w: &mut LjosWorld) -> StepResult {
    w.author().0.call_inspector_and_stay()
}

#[then("the client is answered again on that connection")]
fn client_answered_again(w: &mut LjosWorld) -> StepResult {
    w.author().0.answered_again()
}

#[then(regex = r"^the first (\d+) calls are answered$")]
fn calls_answered(w: &mut LjosWorld, first: usize) -> StepResult {
    w.author().0.calls_answered(first)
}

#[then(regex = r#"^call (\d+) is refused with status (\d+) and "([^"]+)"$"#)]
fn call_refused(w: &mut LjosWorld, nth: usize, status: u16, header: String) -> StepResult {
    w.author().0.call_refused(nth, status, &header)
}

#[then(regex = r"^call (\d+) is refused as the scenarios' own listener refuses a call$")]
fn call_refused_as_by_listener(w: &mut LjosWorld, nth: usize) -> StepResult {
    w.author().0.call_refused_as_by_listener(nth)
}

#[then(regex = r"^the started application's token file says (\d+) calls a second$")]
fn token_file_rate(w: &mut LjosWorld, rate: u64) -> StepResult {
    w.author().0.token_file_rate(rate)
}

// Who may get at the token (ARCHITECTURE.md §19.7): the mode is read from
// the system, as somebody else trying the directory would meet it.
#[given(regex = r#"^the project's directory "([^"]+)" was made with the mode (\d+)$"#)]
fn project_dir_made_with_mode(w: &mut LjosWorld, dir: String, mode: String) -> StepResult {
    let (author, files) = w.author();
    author.make_dir(files, &dir, &mode)
}

#[then(regex = r#"^the project's directory "([^"]+)" has the mode (\d+)$"#)]
fn project_dir_has_mode(w: &mut LjosWorld, dir: String, mode: String) -> StepResult {
    let (author, files) = w.author();
    author.dir_has_mode(files, &dir, &mode)
}

#[given(regex = r#"^the project's directory "([^"]+)" is a link to "([^"]+)"$"#)]
fn project_dir_is_link(w: &mut LjosWorld, dir: String, to: String) -> StepResult {
    let (author, files) = w.author();
    author.make_dir_link(files, &dir, &to)
}

// A command's output under a name it made for itself, listed with `*`.
#[then(regex = r#"^the project's files under "([^"]+)" ending in "([^"]+)" are:$"#)]
fn project_files_under_are(
    w: &mut LjosWorld,
    dir: String,
    ending: String,
    step: &Step,
) -> StepResult {
    let want = author_doc(step)?;
    let (author, files) = w.author();
    author.files_under_are(files, &dir, &ending, &want)
}

#[then(regex = r#"^the project's directory "([^"]+)" holds no file$"#)]
fn project_dir_holds_no_file(w: &mut LjosWorld, dir: String) -> StepResult {
    let (author, files) = w.author();
    author.dir_holds_no_file(files, &dir)
}

#[then(regex = r"^the started application's token file has the mode (\d+)$")]
fn token_file_mode(w: &mut LjosWorld, mode: String) -> StepResult {
    w.author().0.token_file_has_mode(&mode)
}

#[then(regex = r#"^the application's errors mention "(.*)"$"#)]
fn application_errors_mention(w: &mut LjosWorld, text: String) -> StepResult {
    w.author().0.errors_mention(&unquoted(&text))
}

#[then(regex = r#"^the prompt contains "(.*)"$"#)]
fn prompt_contains(w: &mut LjosWorld, text: String) -> StepResult {
    let text = unquoted(&text);
    let prompt = &w.author().0.seen()?.answered()?.text;
    if prompt.contains(&text) {
        Ok(())
    } else {
        Err(format!("{text:?} is not in the prompt:\n{prompt}"))
    }
}

#[then(regex = r#"^the prompt names the tools "([^"]+)"$"#)]
fn prompt_names(w: &mut LjosWorld, names: String) -> StepResult {
    let names: Vec<&str> = names.split(',').map(str::trim).collect();
    w.author().0.prompt_names(&names)
}

#[then(regex = r#"^the agent is offered the prompts "([^"]+)"$"#)]
fn agent_offered_prompts(w: &mut LjosWorld, names: String) -> StepResult {
    let names: Vec<&str> = names.split(',').map(str::trim).collect();
    let (author, files) = w.author();
    let offered = author.prompts(files)?;
    if offered == names {
        Ok(())
    } else {
        Err(format!("the agent is offered the prompts {offered:?}"))
    }
}

#[then(regex = r#"^the authoring tools' instructions match "(.*)"$"#)]
fn author_instructions_match(w: &mut LjosWorld, re: String) -> StepResult {
    w.author().0.seen()?.instructions_match(&unquoted(&re))
}

#[then(regex = r#"^the answer's "(/[^"]*)" is:$"#)]
fn answer_text_is(w: &mut LjosWorld, pointer: String, step: &Step) -> StepResult {
    let want = author_doc(step)?;
    w.author().0.answer_text_is(&pointer, &want)
}

#[then(regex = r#"^the file "([^"]+)" is:$"#)]
fn file_is(w: &mut LjosWorld, name: String, step: &Step) -> StepResult {
    let want = author_doc(step)?;
    // After `When the files are checked` (or migrated), the project is the
    // one the check read and wrote, not the author's. A file the scenario
    // gave keeps the spaces its doc string is indented by, and what was
    // added to it is indented as it is.
    if let Some(actual) = w.checked_file(&name) {
        let actual = actual?;
        return if crate::author::same_text(&crate::author::text_of(actual), &want) {
            Ok(())
        } else {
            Err(format!("the file {name:?} is:\n{actual}"))
        };
    }
    let (author, files) = w.author();
    author.file_is(files, &name, &want)
}

// A report a command wrote, say, of which a line or two is what counts. Read
// lossily, so a picture's text header (a PPM's `P6`) can be checked too.
#[then(regex = r#"^the file "([^"]+)" mentions "(.*)"$"#)]
fn file_mentions(w: &mut LjosWorld, name: String, text: String) -> StepResult {
    let text = unquoted(&text);
    let (author, files) = w.author();
    let path = author.project_path(files, &name)?;
    let bytes = std::fs::read(&path).map_err(|e| format!("cannot read {name:?}: {e}"))?;
    let actual = String::from_utf8_lossy(&bytes);
    if actual.contains(&text) {
        Ok(())
    } else {
        Err(format!(
            "the file {name:?} does not mention {text:?}:\n{actual}"
        ))
    }
}

// The directory stands for `/`: `proc/meminfo`, `proc/self/cgroup` and
// `sys/fs/cgroup/…/memory.max` are read under it.
#[then(
    regex = r#"^a (desktop|phone) with the system files under "([^"]+)" keeps up to ([\d.]+) MiB of decoded pictures$"#
)]
fn image_budget(w: &mut LjosWorld, class: String, root: String, mib: f64) -> StepResult {
    use ljos_runtime::{DeviceClass, image_cache_budget, usable_memory_under};
    let (author, files) = w.author();
    let root = author.project_path(files, &root)?;
    let class = if class == "phone" {
        DeviceClass::Phone
    } else {
        DeviceClass::Desktop
    };
    let bytes = image_cache_budget(class, usable_memory_under(&root));
    #[allow(clippy::cast_precision_loss)]
    let actual = bytes as f64 / (1024.0 * 1024.0);
    // To the hundredth of a MiB the scenario names it by.
    if (actual - mib).abs() < 0.005 {
        Ok(())
    } else {
        Err(format!("the budget is {actual:.2} MiB ({bytes} bytes)"))
    }
}

// The value is JSON, as in `the answer's "/pointer" is V`.
#[then(regex = r#"^the JSON file "([^"]+)" has "(/[^"]*)" equal to (.+)$"#)]
fn json_file_has(w: &mut LjosWorld, name: String, pointer: String, json: String) -> StepResult {
    let want = value::parse(&json)?;
    let (author, files) = w.author();
    author.json_file_has(files, &name, &pointer, &want)
}

#[then(regex = r#"^the picture "([^"]+\.png)" is (\d+) by (\d+) pixels$"#)]
fn picture_file_is(w: &mut LjosWorld, name: String, width: u32, height: u32) -> StepResult {
    let (author, files) = w.author();
    author.picture_is(files, &name, width, height)
}

#[then(
    regex = r#"^the pixel at (\d+), (\d+) of the picture "([^"]+\.png)" is (transparent|"[#][0-9a-fA-F]{6}")$"#
)]
fn picture_file_pixel(w: &mut LjosWorld, x: u32, y: u32, name: String, want: String) -> StepResult {
    let (author, files) = w.author();
    author.picture_pixel_is(files, &name, x, y, want.trim_matches('"'))
}

#[then(regex = r#"^the pictures "([^"]+\.png)" and "([^"]+\.png)" have the same pixels$"#)]
fn pictures_alike(w: &mut LjosWorld, a: String, b: String) -> StepResult {
    let (author, files) = w.author();
    author.pictures_alike(files, &a, &b)
}

#[then("the command prints:")]
fn command_prints(w: &mut LjosWorld, step: &Step) -> StepResult {
    let want = author_doc(step)?;
    w.author().0.ran()?.printed(&want)
}

#[then("the command's standard output is:")]
fn command_standard_output(w: &mut LjosWorld, step: &Step) -> StepResult {
    let want = author_doc(step)?;
    w.author().0.ran()?.printed_alone(&want)
}

#[then(regex = r"^the command exits with status (\d+)$")]
fn command_exits(w: &mut LjosWorld, status: i32) -> StepResult {
    w.author().0.ran()?.exited(status)
}

#[then(regex = r#"^the command's output mentions "(.*)"$"#)]
fn command_mentions(w: &mut LjosWorld, text: String) -> StepResult {
    w.author().0.ran()?.mentions(&unquoted(&text), true)
}

#[then(regex = r#"^the command's output mentions "(.*)" once$"#)]
fn command_mentions_once(w: &mut LjosWorld, text: String) -> StepResult {
    w.author().0.ran()?.mentions_once(&unquoted(&text))
}

#[then(regex = r#"^the command's output does not mention "(.*)"$"#)]
fn command_mentions_not(w: &mut LjosWorld, text: String) -> StepResult {
    w.author().0.ran()?.mentions(&unquoted(&text), false)
}

// A set laid out by `mise run bundle --dylib`
// (features/tooling/runtime-modules.feature): a program, the shared
// runtime and Rust's standard library, and what two of its programs share.

#[given(regex = r#"^a set laid out by the bundle with "--dylib"$"#)]
fn set_laid_out(w: &mut LjosWorld) -> StepResult {
    w.author().0.take_set()
}

#[then(regex = r#"^the set holds ((?:"[^"]+"(?:, | and )?)+), and nothing else$"#)]
fn set_holds(w: &mut LjosWorld, list: String) -> StepResult {
    let names: Vec<String> = list
        .split('"')
        .skip(1)
        .step_by(2)
        .map(str::to_owned)
        .collect();
    w.author().0.set_holds_only(&names)
}

#[then("the set's program finds the runtime through its own directory, not the system's")]
fn set_finds_runtime(w: &mut LjosWorld) -> StepResult {
    w.author().0.set_finds_runtime()
}

#[when("two copies of the set's program run headless until both are idle")]
fn set_runs_twice(w: &mut LjosWorld) -> StepResult {
    w.author().0.run_set_twice()
}

#[then("each copy maps the set's runtime and is counted only part of its pages")]
fn runtime_shared(w: &mut LjosWorld) -> StepResult {
    w.author().0.runtime_shared()
}

#[rustfmt::skip]
#[then("a program built on the facade without --dylib needs no library of Ljós's or of Rust's to start")]
fn static_stands_alone(_w: &mut LjosWorld) -> StepResult {
    crate::author::static_program_stands_alone()
}

// A program of a set that loads a module the first time a file imports it
// (features/tooling/runtime-modules.feature, step D2 of
// docs/research/15-runtime-modules.md): laid out from the scenario's own
// files with every module library the bundle makes, and run headless.

#[given(regex = r#"^a program built with "([^"]+)"$"#)]
fn program_built(w: &mut LjosWorld, flags: String) -> StepResult {
    w.author().0.build_program(&flags)
}

#[given(regex = r#"^a program built with "([^"]+)" that has loaded "([^"]+)"$"#)]
fn program_that_loaded(w: &mut LjosWorld, flags: String, uri: String) -> StepResult {
    w.author().0.program_that_loaded(&flags, &uri)
}

#[given(regex = r#"^the file "(lib/[^"]+)" is removed$"#)]
fn set_file_removed(w: &mut LjosWorld, file: String) -> StepResult {
    w.author().0.program()?.remove(&file)
}

#[given(regex = r#"^"(lib/[^"]+)" is replaced by the same module from another build$"#)]
fn set_file_of_another_build(w: &mut LjosWorld, file: String) -> StepResult {
    w.author().0.program()?.from_other_build(&file)
}

#[when(regex = r#"^the program loads "([^"]+)"$"#)]
fn program_loads(w: &mut LjosWorld, file: String) -> StepResult {
    let (author, files) = w.author_acts();
    author.program_loads(files, &file)
}

// A program its users change, with the compiler a module of the set
// (step D4): given a directory of its user's files, empty when it starts.

#[given("the user's directory is empty")]
fn users_directory_empty(w: &mut LjosWorld) -> StepResult {
    w.author().0.program()?.with_user_dir()
}

#[when("the program starts")]
fn program_starts(w: &mut LjosWorld) -> StepResult {
    w.author().0.program()?.start()
}

#[when(regex = r#"^the user writes "([^"]+)" in their directory$"#)]
fn user_writes(w: &mut LjosWorld, name: String) -> StepResult {
    w.author().0.program()?.user_writes(&name)
}

#[then(regex = r#"^the program shows the user's "([^"]+)"$"#)]
fn program_shows_users(w: &mut LjosWorld, name: String) -> StepResult {
    w.author().0.program()?.shows_users(&name)
}

// The observer on a set's program, which loads its modules as one ships:
// its window is driven by the observer steps (steps/probes.rs).
#[when("the program is observed")]
fn program_observed(w: &mut LjosWorld) -> StepResult {
    let token = w.author().0.program()?.inspector_token()?;
    w.each(|b| b.probes()?.observe_program(&token))
}

#[when("the item that imported it is destroyed")]
fn module_item_destroyed(w: &mut LjosWorld) -> StepResult {
    w.author().0.program()?.item_gone()
}

#[when(regex = r"^the program is idle for (\d+) seconds?$")]
fn program_idle(w: &mut LjosWorld, seconds: u64) -> StepResult {
    w.author()
        .0
        .program()?
        .leave_idle(std::time::Duration::from_secs(seconds))
}

#[then(regex = r#"^the log says "(.*)"$"#)]
fn program_log_says(w: &mut LjosWorld, text: String) -> StepResult {
    w.author().0.program()?.log_says(&unquoted(&text))
}

#[then(regex = r#"^the log does not say "(.*)"$"#)]
fn program_log_does_not_say(w: &mut LjosWorld, text: String) -> StepResult {
    w.author().0.program()?.log_does_not_say(&unquoted(&text))
}

#[then(regex = r#"^the program's loaded modules are ((?:"[^"]+"(?:, | and )?)+)$"#)]
fn program_loaded_modules(w: &mut LjosWorld, list: String) -> StepResult {
    let uris: Vec<String> = list
        .split('"')
        .skip(1)
        .step_by(2)
        .map(str::to_owned)
        .collect();
    w.author().0.program()?.loaded_modules_are(&uris)
}

#[then("the program's loaded modules are empty")]
fn program_loaded_no_modules(w: &mut LjosWorld) -> StepResult {
    w.author().0.program()?.loaded_modules_are(&[])
}

#[then(regex = r#"^no file under "([^"]+)" is mapped by the program$"#)]
fn program_maps_nothing_under(w: &mut LjosWorld, dir: String) -> StepResult {
    w.author().0.program()?.maps_nothing_under(&dir)
}

#[then(regex = r#"^loading fails with "(.*)"$"#)]
fn program_loading_fails(w: &mut LjosWorld, text: String) -> StepResult {
    w.author().0.program()?.failed_with(&unquoted(&text))
}

#[then("the program used no CPU time while idle")]
fn program_used_no_cpu(w: &mut LjosWorld) -> StepResult {
    w.author().0.program()?.used_no_cpu()
}

// What an agent sees of the program's modules through its inspector (step
// D3): the program is built with --inspector, and the call goes through
// `ljos attach` as an agent's would.

#[when(regex = r#"^an agent calls the inspector tool "([^"]+)"$"#)]
fn agent_calls_inspector(w: &mut LjosWorld, tool: String) -> StepResult {
    w.author().0.program()?.inspect(&tool)
}

#[rustfmt::skip]
#[then(regex = r#"^the answer lists "([^"]+)" with its library path, its runtime build and how long it took to load$"#)]
fn answer_lists_module(w: &mut LjosWorld, uri: String) -> StepResult {
    w.author().0.program()?.answer_lists_module(&uri)
}

#[then("the answer lists the runtime itself with its build")]
fn answer_lists_runtime(w: &mut LjosWorld) -> StepResult {
    w.author().0.program()?.answer_lists_runtime()
}

#[then(regex = r#"^the answer says the program could still load "([^"]+)" for "([^"]+)"$"#)]
fn answer_can_load(w: &mut LjosWorld, library: String, of: String) -> StepResult {
    w.author().0.program()?.answer_can_load(&library, &of)
}

#[then(regex = r#"^the answer does not say the program could still load "([^"]+)"$"#)]
fn answer_cannot_load(w: &mut LjosWorld, library: String) -> StepResult {
    w.author().0.program()?.answer_cannot_load(&library)
}

// A packed application (features/tooling/packed-log.feature): the project
// compiled into a pack and run by a program on the `ljos` facade.

#[when("the packed application runs")]
fn packed_runs(w: &mut LjosWorld) -> StepResult {
    let (author, files) = w.author_acts();
    author.run_packed(files, Log::Stderr, Errors::Read, &Given::default())
}

// A shaken program run with an update of its QML, which it takes or
// refuses for what it was built without (docs/research/14-tree-shaking.md
// §7, S9).
#[when(
    regex = r#"^the shaken program runs with the update in "([^"]+)"( signed with its key| signed with another key| signed with its key and changed after)?$"#
)]
fn shaken_runs_updated(w: &mut LjosWorld, update: String, signed: String) -> StepResult {
    let (author, files) = w.author_acts();
    author.run_updated(files, &update, signing(&signed))
}

/// How an update is signed, as a step's ending says it.
fn signing(said: &str) -> Signing {
    match said.trim() {
        "" => Signing::Unsigned,
        "signed with another key" => Signing::Other,
        "signed with its key and changed after" => Signing::OwnChanged,
        _ => Signing::Own,
    }
}

#[given("the shaken program takes only updates signed with its key")]
fn shaken_takes_signed(w: &mut LjosWorld) -> StepResult {
    let (author, files) = w.author_acts();
    author.updates_signed_only(files)
}

#[given(regex = r"^an update on trial is promoted after (\d+) milliseconds? of quiet$")]
fn trial_quiet(w: &mut LjosWorld, ms: u64) -> StepResult {
    let (author, files) = w.author_acts();
    author.trial_quiet(files, ms)
}

// A shaken program that keeps its updates in A/B slots and runs a new
// one on trial (ARCHITECTURE §12.2).
#[when(
    regex = r#"^the shaken program receives the update in "([^"]+)"( signed with its key)? and starts$"#
)]
fn shaken_receives(w: &mut LjosWorld, update: String, signed: String) -> StepResult {
    let (author, files) = w.author_acts();
    author.start_slotted(files, Some((&update, signing(&signed))), false)
}

#[when("the shaken program starts again")]
fn shaken_starts_again(w: &mut LjosWorld) -> StepResult {
    let (author, files) = w.author_acts();
    author.start_slotted(files, None, false)
}

#[when("the shaken program is told to roll back and starts")]
fn shaken_rolls_back(w: &mut LjosWorld) -> StepResult {
    let (author, files) = w.author_acts();
    author.start_slotted(files, None, true)
}

#[when(regex = r#"^the packed application runs with the arguments "(.*)"$"#)]
fn packed_runs_with_arguments(w: &mut LjosWorld, own: String) -> StepResult {
    let given = Given {
        args: own.split_whitespace().map(str::to_owned).collect(),
        ..Given::default()
    };
    let (author, files) = w.author_acts();
    author.run_packed(files, Log::Stderr, Errors::Read, &given)
}

#[when(regex = r#"^the packed application runs with "([A-Z_]+)" set to "(.*)"$"#)]
fn packed_runs_with_variable(w: &mut LjosWorld, name: String, value: String) -> StepResult {
    let given = Given {
        env: vec![(name, value)],
        ..Given::default()
    };
    let (author, files) = w.author_acts();
    author.run_packed(files, Log::Stderr, Errors::Read, &given)
}

#[when(
    regex = r"^the packed application runs with (its own log handler|a log handler set as it starts|its log kept|its errors never read|its errors read late|its errors closed)$"
)]
fn packed_runs_with(w: &mut LjosWorld, how: String) -> StepResult {
    let (log, errors) = match how.as_str() {
        "its own log handler" => (Log::Own, Errors::Read),
        "a log handler set as it starts" => (Log::Setup, Errors::Read),
        "its log kept" => (Log::Kept, Errors::Read),
        "its errors never read" => (Log::Stderr, Errors::NeverRead),
        "its errors read late" => (Log::Stderr, Errors::ReadLate),
        _ => (Log::Stderr, Errors::Closed),
    };
    let (author, files) = w.author_acts();
    author.run_packed(files, log, errors, &Given::default())
}

#[when("the author starts the packed application")]
fn packed_starts(w: &mut LjosWorld) -> StepResult {
    let (author, files) = w.author_acts();
    author.start_packed(files)
}

#[then(
    regex = r#"^the packed application's (errors|output) (mentions?|do not mention|does not mention) "(.*)"$"#
)]
fn packed_says(w: &mut LjosWorld, what: String, verb: String, text: String) -> StepResult {
    let mentions = verb.starts_with("mention");
    w.author()
        .0
        .packed_says(what == "output", &unquoted(&text), mentions)
}

// A shaken program built for one Controls style, started with the
// author's environment (features/tooling/tree-shaking.feature).

#[when(regex = r#"^the shaken program built for the style "([^"]+)" starts$"#)]
fn shaken_starts(w: &mut LjosWorld, style: String) -> StepResult {
    let (author, files) = w.author_acts();
    author.start_built_for(files, &style)
}

#[then(regex = r#"^the shaken program's errors (mention|do not mention) "(.*)"$"#)]
fn shaken_says(w: &mut LjosWorld, verb: String, text: String) -> StepResult {
    w.author()
        .0
        .shaken_says(&unquoted(&text), verb == "mention")
}

#[then(regex = r"^the packed application ended within (\d+) seconds?$")]
fn packed_ended_within(w: &mut LjosWorld, seconds: u64) -> StepResult {
    w.author()
        .0
        .packed_took_at_most(std::time::Duration::from_secs(seconds))
}

// A pack as a build script writes it (features/tooling/pack-files.feature).

#[when("the project is packed")]
fn project_packed(w: &mut LjosWorld) -> StepResult {
    pack_as(w, &Packing::default())
}

#[when("the project is packed with the files that do not compile")]
fn project_packed_keeping_failures(w: &mut LjosWorld) -> StepResult {
    pack_as(
        w,
        &Packing {
            keep_failing: true,
            ..Packing::default()
        },
    )
}

#[when(regex = r#"^the project is packed carrying only "([^"]+)" files$"#)]
fn project_packed_with_kinds(w: &mut LjosWorld, kinds: String) -> StepResult {
    let kinds = kinds.split(',').map(|k| k.trim().to_owned()).collect();
    pack_as(
        w,
        &Packing {
            kinds: Some(kinds),
            ..Packing::default()
        },
    )
}

#[when("the project is packed for a program its users may change")]
fn project_packed_with_sources(w: &mut LjosWorld) -> StepResult {
    pack_as(
        w,
        &Packing {
            sources: true,
            // Through the path a shaken build takes, which must keep
            // everything for a program its users may change.
            shaken: true,
            ..Packing::default()
        },
    )
}

#[when("the project is packed shaken")]
fn project_packed_shaken(w: &mut LjosWorld) -> StepResult {
    pack_as(
        w,
        &Packing {
            shaken: true,
            ..Packing::default()
        },
    )
}

#[when(regex = r#"^the project is packed shaken keeping "([^"]+)"$"#)]
fn project_packed_shaken_keeping(w: &mut LjosWorld, pattern: String) -> StepResult {
    pack_as(
        w,
        &Packing {
            shaken: true,
            keep: vec![pattern],
            ..Packing::default()
        },
    )
}

// A shaken pack drops the files' descriptions unless told to keep them
// (docs/research/14-tree-shaking.md §7, S7).
#[when("the project is packed shaken keeping its descriptions")]
fn project_packed_shaken_with_docs(w: &mut LjosWorld) -> StepResult {
    pack_as(
        w,
        &Packing {
            shaken: true,
            docs: Some(false),
            ..Packing::default()
        },
    )
}

// A shaken pack carries the catalogues of the locales it ships alone
// (docs/research/14-tree-shaking.md §7, S8).
#[when(regex = r#"^the project is packed shaken for the locale "([^"]+)"$"#)]
fn project_packed_shaken_for(w: &mut LjosWorld, locale: String) -> StepResult {
    pack_as(
        w,
        &Packing {
            shaken: true,
            locales: vec![locale],
            ..Packing::default()
        },
    )
}

// A shaken pack cuts the fonts it is told to the characters its program
// writes out (§7, S8).
#[when(regex = r#"^the project is packed shaken cutting the font "([^"]+)"$"#)]
fn project_packed_shaken_cutting(w: &mut LjosWorld, pattern: String) -> StepResult {
    pack_as(
        w,
        &Packing {
            shaken: true,
            subset: vec![pattern],
            ..Packing::default()
        },
    )
}

#[when("the project is packed carrying no other files")]
fn project_packed_bare(w: &mut LjosWorld) -> StepResult {
    pack_as(
        w,
        &Packing {
            kinds: Some(Vec::new()),
            ..Packing::default()
        },
    )
}

fn pack_as(w: &mut LjosWorld, packing: &Packing) -> StepResult {
    let (author, files) = w.author_acts();
    author.pack(files, packing)
}

/// The cells of a table's column `column` below its heading.
fn column(step: &Step, column: usize) -> Result<Vec<String>, String> {
    let table = step.table.as_ref().ok_or("the step needs a table")?;
    table
        .rows
        .iter()
        .skip(1)
        .map(|row| {
            row.get(column)
                .map(|cell| cell.trim().to_owned())
                .ok_or_else(|| format!("a row of the table has no column {}", column + 1))
        })
        .collect()
}

#[then("the pack carries the files:")]
fn pack_carries(w: &mut LjosWorld, step: &Step) -> StepResult {
    let want = column(step, 0)?;
    let source = w.author().0.packed_source()?;
    let carried: Vec<&str> = source.resources().map(|(path, _)| path).collect();
    if carried == want {
        Ok(())
    } else {
        Err(format!("the pack carries {carried:?}, not {want:?}"))
    }
}

// Every file the pack lists as left out, which the program says so of when
// it is asked for one; no other.
#[then("the pack lists as left out the files:")]
fn pack_lists_left_out(w: &mut LjosWorld, step: &Step) -> StepResult {
    let want = column(step, 0)?;
    let source = w.author().0.packed_source()?;
    let left_out: Vec<&str> = source.left_out_files().collect();
    if left_out == want {
        Ok(())
    } else {
        Err(format!(
            "the pack lists as left out {left_out:?}, not {want:?}"
        ))
    }
}

// The source texts of the messages a pack's catalogue of `language` carries
// (`i18n/<language>.ljl`), each by its context when it has one
// (`Main: Open`), every one in order; no other.
#[then(regex = r#"^the pack's catalogue "([^"]+)" carries the messages:$"#)]
fn pack_catalogue_carries(w: &mut LjosWorld, language: String, step: &Step) -> StepResult {
    let want = column(step, 0)?;
    let source = w.author().0.packed_source()?;
    let key = format!("i18n/{language}.ljl");
    let bytes = source
        .resource(&key)
        .ok_or_else(|| format!("the pack carries no {key}"))?;
    let catalogue = ljos_i18n::Ljl::open(&bytes[..])
        .map_err(|e| format!("{key} does not read: {e}"))?
        .catalog();
    let named = |context: &str, text: &str| {
        if context.is_empty() {
            text.to_owned()
        } else {
            format!("{context}: {text}")
        }
    };
    let mut carried: Vec<String> = catalogue
        .texts()
        .into_iter()
        .map(|(key, _)| named(key.context, key.source))
        .chain(catalogue.ids().into_iter().map(|(id, _)| id.to_owned()))
        .chain(
            catalogue
                .messages()
                .into_iter()
                .map(|(context, message, _)| named(context, message)),
        )
        .collect();
    carried.sort();
    if carried == want {
        Ok(())
    } else {
        Err(format!("{key} carries {carried:?}, not {want:?}"))
    }
}

// Of a font the pack carries, how many glyphs draw something: those of a
// cut font it left out are there, empty, so that the others keep their
// numbers.
#[then(regex = r#"^the pack's font "([^"]+)" draws (\d+) of its (\d+) glyphs$"#)]
fn pack_font_draws(w: &mut LjosWorld, key: String, drawn: usize, glyphs: usize) -> StepResult {
    let source = w.author().0.packed_source()?;
    let bytes = source
        .resource(&key)
        .ok_or_else(|| format!("the pack carries no {key}"))?;
    let (has, of) = crate::fixture::glyphs_drawn(&bytes[..])?;
    if (has, of) == (drawn, glyphs) {
        Ok(())
    } else {
        Err(format!("{key} draws {has} of its {of} glyphs"))
    }
}

// Every address the pack names a file by, with the file; no other.
#[then("the pack names its files at the addresses:")]
fn pack_addresses(w: &mut LjosWorld, step: &Step) -> StepResult {
    let (addresses, keys) = (column(step, 0)?, column(step, 1)?);
    let want: Vec<(&str, &str)> = addresses
        .iter()
        .map(String::as_str)
        .zip(keys.iter().map(String::as_str))
        .collect();
    let source = w.author().0.packed_source()?;
    let named: Vec<(&str, &str)> = source.resource_addresses().collect();
    if named == want {
        Ok(())
    } else {
        Err(format!("the pack names {named:?}, not {want:?}"))
    }
}

// The QML files the pack carries by key, every one: a build that keeps
// everything (features/tooling/tree-shaking.feature).
#[then("the pack carries the QML files:")]
fn pack_carries_qml(w: &mut LjosWorld, step: &Step) -> StepResult {
    let want = column(step, 0)?;
    let source = w.author().0.packed_source()?;
    let carried: Vec<&str> = source.keys().collect();
    if carried == want {
        Ok(())
    } else {
        Err(format!(
            "the pack carries the QML files {carried:?}, not {want:?}"
        ))
    }
}

// What the reach beside the pack says (docs/research/14-tree-shaking.md
// §3). A type is named when some module of the reach has it: the steps say
// what is in and what is out, not every type a file brings with it.
#[then(regex = r#"^the reach names the types "([^"]+)"$"#)]
fn reach_names_types(w: &mut LjosWorld, types: String) -> StepResult {
    let reach = w.author().0.packed_reach()?;
    let named = reach.types();
    let missing: Vec<&str> = types
        .split(',')
        .map(str::trim)
        .filter(|ty| !named.contains(ty))
        .collect();
    if missing.is_empty() {
        Ok(())
    } else {
        Err(format!(
            "the reach does not name {missing:?}; it names {named:?}"
        ))
    }
}

#[then(regex = r#"^the reach does not name the type "([^"]+)"$"#)]
fn reach_leaves_out_type(w: &mut LjosWorld, ty: String) -> StepResult {
    let reach = w.author().0.packed_reach()?;
    let named = reach.types();
    if named.contains(ty.as_str()) {
        Err(format!("the reach names {ty:?}: {:?}", reach.modules))
    } else {
        Ok(())
    }
}

// A program for a device, as its firmware's build script makes it, or for
// a panel, which is built the same way
// (features/tooling/size-tiers.feature).

#[when(regex = r"^the program is built for a (device|panel)$")]
fn built_for_device(w: &mut LjosWorld, tier: String) -> StepResult {
    let (author, files) = w.author_acts();
    author.build_for_device(files, tier_named(&tier)?)
}

fn tier_named(name: &str) -> Result<Tier, String> {
    name.parse::<Tier>().map_err(|e| e.to_string())
}

// Every file the program carries, with its extension; no other.
#[then(regex = r"^the (device|panel)'s program has the files:$")]
fn device_has_files(w: &mut LjosWorld, tier: String, step: &Step) -> StepResult {
    let want = column(step, 0)?;
    let program = w.author().0.device(tier_named(&tier)?)?.as_ref()?;
    if program.files == want {
        Ok(())
    } else {
        Err(format!(
            "it has the files {:?}, not {want:?}",
            program.files
        ))
    }
}

#[then(regex = r#"^the build for a (device|panel) fails with "(.*)"$"#)]
fn device_build_fails(w: &mut LjosWorld, tier: String, text: String) -> StepResult {
    let text = unquoted(&text);
    match w.author().0.device(tier_named(&tier)?)? {
        Ok(program) => Err(format!("it was built, of the files {:?}", program.files)),
        Err(why) if why.contains(&text) => Ok(()),
        Err(why) => Err(format!(
            "it fails with {why:?}, which does not say {text:?}"
        )),
    }
}

// Every component file the reach names, with its extension; no other.
#[then("the reach names the files:")]
fn reach_names_files(w: &mut LjosWorld, step: &Step) -> StepResult {
    let want = column(step, 0)?;
    let reach = w.author().0.packed_reach()?;
    let named: Vec<&str> = reach.files.iter().map(String::as_str).collect();
    if named == want {
        Ok(())
    } else {
        Err(format!("the reach names the files {named:?}, not {want:?}"))
    }
}

/// The file the pack carries by `key` (`Main`), as the program reads it.
fn packed_file(
    w: &mut LjosWorld,
    key: &str,
) -> Result<std::sync::Arc<ljos_ir::CompiledFile>, String> {
    use ljos_engine::ComponentSource as _;
    let source = w.author().0.packed_source()?;
    source.load(key).ok_or_else(|| {
        let keys: Vec<&str> = source.keys().collect();
        format!("the pack carries no QML file {key:?}; it carries {keys:?}")
    })
}

// An inline component a shaken pack leaves out keeps its place, with its
// root's type alone (docs/research/14-tree-shaking.md §7, S7). One whose
// root holds nothing looks the same either way, so a scenario gives the
// component it means to see left out something to lose.
#[then(
    regex = r#"^the pack's file "([^"]+)" (carries|leaves out) the inline component "([^"]+)"$"#
)]
fn pack_inline_component(w: &mut LjosWorld, key: String, verb: String, name: String) -> StepResult {
    let file = packed_file(w, &key)?;
    let component = file
        .components
        .iter()
        .find(|c| c.kind == ljos_ir::ComponentKind::Inline && c.name == name)
        .ok_or_else(|| format!("{key} has no inline component {name:?}"))?;
    let hollow = match component.objects.as_slice() {
        [root] => {
            *root
                == ljos_ir::ObjectDef {
                    ty: root.ty.clone(),
                    key: root.key.clone(),
                    span: root.span,
                    ..ljos_ir::ObjectDef::default()
                }
        }
        _ => false,
    };
    match (verb == "carries", hollow) {
        (true, false) | (false, true) => Ok(()),
        (true, true) => Err(format!("{key} carries {name} with nothing in it")),
        (false, false) => Err(format!(
            "{key} carries {name}, {} objects: {:?}",
            component.objects.len(),
            component.objects.first()
        )),
    }
}

/// The text of the script module `key` (`logic.lts`) in every file of the
/// pack that imports it, each as a build carries it.
fn packed_module(w: &mut LjosWorld, key: &str) -> Result<Vec<String>, String> {
    use ljos_engine::ComponentSource as _;
    let source = w.author().0.packed_source()?;
    let texts: Vec<String> = source
        .keys()
        .filter_map(|file| source.load(file))
        .flat_map(|file| {
            file.scripts
                .iter()
                .filter(|script| script.key == key)
                .map(|script| script.source.clone())
                .collect::<Vec<_>>()
        })
        .collect();
    if texts.is_empty() {
        return Err(format!("no file of the pack imports the module {key:?}"));
    }
    Ok(texts)
}

// The names a module exports as a shaken pack carries it, every one, in
// order; a module nothing reads exports none and does not run
// (docs/research/14-tree-shaking.md §7, S7; DIALECT §4.4).
#[then(regex = r#"^the pack's module "([^"]+)" exports "([^"]+)"$"#)]
fn pack_module_exports(w: &mut LjosWorld, key: String, names: String) -> StepResult {
    let want: Vec<&str> = names.split(',').map(str::trim).collect();
    for text in packed_module(w, &key)? {
        let exports = ljos_compiler::prune::exports(&text)
            .ok_or_else(|| format!("{key} is not a module as the compiler writes one: {text}"))?;
        let named: Vec<&str> = exports.iter().map(String::as_str).collect();
        if named != want {
            return Err(format!("{key} exports {named:?}, not {want:?}"));
        }
    }
    Ok(())
}

#[then(regex = r#"^the pack's module "([^"]+)" is not run$"#)]
fn pack_module_skipped(w: &mut LjosWorld, key: String) -> StepResult {
    for text in packed_module(w, &key)? {
        if text != ljos_compiler::prune::SKIPPED_MODULE {
            return Err(format!("{key} runs: {text}"));
        }
    }
    Ok(())
}

// The `///` descriptions of every QML file the pack carries
// (docs/DIALECT.md §4.26): nothing that runs reads them.
#[then(regex = r"^the pack (carries|leaves out) the descriptions$")]
fn pack_descriptions(w: &mut LjosWorld, verb: String) -> StepResult {
    use ljos_engine::ComponentSource as _;
    let source = w.author().0.packed_source()?;
    let described: Vec<&str> = source
        .keys()
        .filter(|key| source.load(key).is_some_and(|file| !file.docs.is_empty()))
        .collect();
    match (verb == "carries", described.is_empty()) {
        (true, false) | (false, true) => Ok(()),
        (true, true) => Err("no file of the pack carries a description".to_owned()),
        (false, false) => Err(format!(
            "the pack carries the descriptions of {described:?}"
        )),
    }
}

#[then("the pack carries no files besides its QML")]
fn pack_carries_none(w: &mut LjosWorld) -> StepResult {
    let source = w.author().0.packed_source()?;
    let carried: Vec<&str> = source.resources().map(|(path, _)| path).collect();
    if carried.is_empty() {
        Ok(())
    } else {
        Err(format!("the pack carries {carried:?}"))
    }
}

// Each file by its key, and a part of why it did not compile; no file
// that did is among them.
#[then("the pack says these files did not compile:")]
fn pack_failures(w: &mut LjosWorld, step: &Step) -> StepResult {
    let (keys, whys) = (column(step, 0)?, column(step, 1)?);
    let source = w.author().0.packed_source()?;
    let failed: Vec<(&str, &str)> = source.failures().collect();
    let said = || format!("the pack says {failed:?}");
    if failed.len() != keys.len() {
        return Err(format!("{}, not {} files", said(), keys.len()));
    }
    for (key, why) in keys.iter().zip(&whys) {
        match failed.iter().find(|(k, _)| k == key) {
            Some((_, reason)) if reason.contains(why.as_str()) => {}
            Some(_) => {
                return Err(format!(
                    "{}: why {key} failed does not mention {why:?}",
                    said()
                ));
            }
            None => return Err(format!("{}: {key} is not among them", said())),
        }
    }
    Ok(())
}

#[then(regex = r"^the application has started (no|a) thread to write its errors$")]
fn error_writer(w: &mut LjosWorld, which: String) -> StepResult {
    w.author().0.has_error_writer(which == "a")
}

#[then("the application's errors are empty")]
fn errors_empty(w: &mut LjosWorld) -> StepResult {
    w.author().0.errors_empty()
}
