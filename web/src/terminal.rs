use leptos::prelude::*;

/// Only dispatch local UI actions. Nothing typed here is sent to a shell.
pub fn prompt(commands: Vec<&'static str>, dispatch: impl Fn(&str) + 'static) -> impl IntoView {
    let entry = NodeRef::<leptos::html::Input>::new();
    let message = RwSignal::new(String::new());
    let run = move |ev: web_sys::SubmitEvent| {
        ev.prevent_default();
        let Some(input) = entry.get() else { return };
        let cmd = input.value().trim().to_ascii_lowercase();
        input.set_value("");
        if let Some(name) = commands.iter().find(|name| name.eq_ignore_ascii_case(&cmd)) {
            message.set(String::new());
            dispatch(name);
        } else {
            let prefix = if cmd == "help" || cmd.is_empty() {
                "Commands"
            } else {
                "Unknown command. Try"
            };
            message.set(format!("{prefix}  /  {}", commands.join("  ·  ")));
        }
    };
    view! {
        <form class="prompt" on:submit=run>
            <label for="command">"VLT:/>"</label>
            <input id="command" node_ref=entry aria-label="Terminal command" placeholder="Type help for commands" autocomplete="off" spellcheck="false"/>
            <button type="submit" aria-label="Run command">"↵"</button>
        </form>
        <div class="response" role="status">{move||message.get()}</div>
    }
}
