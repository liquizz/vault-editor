use crate::audio::{Cue, play};
use leptos::prelude::*;

fn completion(commands: &[&str], typed: &str) -> Option<String> {
    let prefix = typed.trim_start().to_ascii_lowercase();
    if prefix.is_empty() {
        return None;
    }
    commands.iter().copied().chain(["help"]).find_map(|name| {
        name.to_ascii_lowercase()
            .strip_prefix(&prefix)
            .filter(|suffix| !suffix.is_empty())
            .map(str::to_owned)
    })
}

fn run_command(cmd: &str, commands: &[&str], message: RwSignal<String>, dispatch: impl Fn(&str)) {
    if commands.contains(&"Layout")
        && (cmd.starts_with("find ") || cmd.starts_with("blueprint save "))
    {
        message.set(String::new());
        play(Cue::Confirm);
        dispatch(cmd);
    } else if let Some(name) = commands.iter().find(|name| name.eq_ignore_ascii_case(cmd)) {
        message.set(String::new());
        if !matches!(*name, "demo" | "open") {
            play(Cue::Confirm);
        }
        dispatch(name);
    } else {
        let prefix = if cmd == "help" || cmd.is_empty() {
            play(Cue::Confirm);
            "Commands"
        } else {
            play(Cue::Error);
            "Unknown command. Try"
        };
        message.set(format!("{prefix}  /  {}", commands.join("  ·  ")));
    }
}

/// Only dispatch local UI actions. Nothing typed here is sent to a shell.
pub fn prompt(commands: Vec<&'static str>, dispatch: impl Fn(&str) + 'static) -> impl IntoView {
    let entry = NodeRef::<leptos::html::Input>::new();
    let message = RwSignal::new(String::new());
    let options = StoredValue::new(commands);
    let ghost = RwSignal::new(None::<(String, String)>);
    let at_end = move || {
        let input = entry.get_untracked()?;
        let text = input.value();
        // Browser selection offsets count UTF-16 code units.
        let end = Some(text.encode_utf16().count() as u32);
        (input.selection_start().ok()? == end && input.selection_end().ok()? == end).then_some(text)
    };
    let predict = move || {
        ghost.set(at_end().and_then(|text| {
            let suffix = options.with_value(|names| completion(names, &text))?;
            Some((text, suffix))
        }));
    };
    let accept = move || {
        let Some((prefix, suffix)) = ghost.get_untracked() else {
            return;
        };
        if let Some(input) = entry.get_untracked()
            && input.value() == prefix
        {
            play(Cue::Select);
            input.set_value(&(prefix + &suffix));
            let _ = input.focus();
        }
        ghost.set(None);
    };
    let keydown = move |ev: web_sys::KeyboardEvent| {
        if ev.is_composing() || ev.ctrl_key() || ev.shift_key() || ev.meta_key() || ev.alt_key() {
            return;
        }
        match ev.key().as_str() {
            "Escape" => ghost.set(None),
            "Tab" | "ArrowRight" if ghost.get_untracked().is_some() && at_end().is_some() => {
                ev.prevent_default();
                accept();
            }
            _ => {}
        }
    };
    let run = move |ev: web_sys::SubmitEvent| {
        ev.prevent_default();
        let Some(input) = entry.get() else { return };
        let raw = input.value();
        let raw = raw.trim();
        let mut cmd = raw.to_ascii_lowercase();
        if cmd.starts_with("blueprint save ") {
            cmd.replace_range(15.., &raw[15..]);
        }
        input.set_value("");
        ghost.set(None);
        let commands = options.get_value();
        run_command(&cmd, &commands, message, &dispatch);
    };
    view! {
        <form class="prompt" on:submit=run>
            <label for="command">"VLT:/>"</label>
            <div class="command-line">
                <div class="ghost" aria-hidden="true">{move||ghost.get().map(|(typed,suffix)|view!{
                    <span>{typed}</span><b>{suffix}</b>
                })}</div>
                <input id="command" prop:value="" node_ref=entry aria-label="Terminal command" placeholder="Type help for commands"
                    autocomplete="off" aria-autocomplete="inline" spellcheck="false" autocapitalize="off"
                    on:input=move |_|{message.set(String::new());predict()}
                    on:keydown=keydown
                    on:keyup=move |ev|if matches!(ev.key().as_str(),"ArrowLeft"|"ArrowRight"|"Home"|"End"){predict()}
                    on:focus=move |_|predict() on:click=move |_|predict()
                    on:select=move |_|predict() on:blur=move |_|ghost.set(None)/>
            </div>
            <button type="button" class="complete" hidden=move||ghost.get().is_none()
                aria-label=move||ghost.get().map(|(prefix,suffix)|format!("Complete {prefix}{suffix}"))
                on:mousedown=move |ev|ev.prevent_default() on:click=move |_|accept()>"Tab"</button>
            <button type="submit" aria-label="Run command">"↵"</button>
        </form>
        <div class="response" role="status">{move||message.get()}</div>
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn predicts_only_available_incomplete_commands() {
        let names = ["Overview", "Dwellers"];
        assert_eq!(completion(&names, "  Dw").as_deref(), Some("ellers"));
        assert_eq!(completion(&names, "h").as_deref(), Some("elp"));
        for text in ["", "  ", "overview", "demo", "res", "dwe ", "💾"] {
            assert_eq!(completion(&names, text), None);
        }
    }
}
