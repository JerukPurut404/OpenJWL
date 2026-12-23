let count = if state == "" { 0 } else { parse_int(state) };
if action == "Add chapter" { count += 1; }
if action == "Reset" { count = 0; }
state = count.to_string();
`Reading goal · ${count} / ${settings.goal} chapters`
