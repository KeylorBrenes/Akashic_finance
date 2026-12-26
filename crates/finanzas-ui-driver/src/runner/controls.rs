use gpui_kit::{base::test_support, test::TestWindowExt, *};

pub(super) fn visible(w: &mut Window, c: &mut App) -> Vec<(String, String)> {
    test_support::begin_frame(w);
    w.render_frame(c);
    let elements = test_support::snapshots(w);
    let mut result = Vec::new();
    for text in test_support::texts(w).iter().filter(|t| t.visible()) {
        let owner = elements
            .iter()
            .filter(|el| text.path().starts_with(el.path()))
            .filter_map(|el| match el.path().last() {
                Some(ElementId::Name(id)) => Some((el.path().len(), id)),
                _ => None,
            })
            .max_by_key(|(depth, _)| *depth);
        let id = owner.map_or_else(String::new, |(_, id)| id.to_string());
        result.push((id, text.text().to_string()));
    }
    result
}

pub(super) fn press(w: &mut Window, c: &mut App, id: &str) -> Result<(), String> {
    let control = w.try_find(id.to_owned());
    let control = control.ok_or_else(|| format!("el control {id} no está en la pantalla"))?;
    if !control.visible() {
        return Err(format!("el control {id} no está visible"));
    }
    w.click(id.to_owned(), c);
    Ok(())
}

/// Opens the list `id` and picks its first option that shows exactly `text`.
pub(super) fn select(w: &mut Window, c: &mut App, id: &str, text: &str) -> Result<(), String> {
    press(w, c, id)?;
    test_support::begin_frame(w);
    w.render_frame(c);
    let elements = test_support::snapshots(w);
    let name = ElementId::Name(id.to_owned().into());
    let control = elements.iter().find(|el| el.path().last() == Some(&name));
    let path = control.map_or(&[][..], |el| el.path());
    let inside = elements.iter().filter(|el| el.path().starts_with(path));
    let with_role = |role| inside.clone().filter(move |el| el.role() == Some(role));
    let mut options: Vec<_> = with_role(Role::ListBoxOption).collect();
    options.sort_by_key(|option| option.bounds().origin.y);
    let texts = test_support::texts(w);
    let shows = |path| {
        texts
            .iter()
            .any(|t| t.text() == text && t.path().starts_with(path))
    };
    let Some(index) = options.iter().position(|option| shows(option.path())) else {
        w.press("escape", c);
        return Err(format!("la opción «{text}» no está en la lista {id}"));
    };
    let center = options[index].bounds().center();
    let window = Bounds::new(Point::default(), w.viewport_size());
    let in_view = window.contains(&center)
        && with_role(Role::ListBox).any(|list| list.bounds().contains(&center));
    match options[index].path().last() {
        Some(option) if in_view => w.within(id.to_owned()).click(option.clone(), c),
        // Out of view there is nothing to click: walk to it with the arrows.
        _ => {
            let ups = std::iter::repeat_n("up", options.len());
            let downs = std::iter::repeat_n("down", index);
            for key in ups.chain(downs).chain(["enter"]) {
                w.press(key, c);
            }
        }
    }
    Ok(())
}

pub(super) fn operate(
    w: &mut Window,
    c: &mut App,
    name: &str,
    fill: Option<&str>,
) -> Result<(), String> {
    let elements = test_support::snapshots(w);
    let controls = elements.iter().filter_map(|el| match el.path().last() {
        Some(ElementId::Name(id)) => Some((el, id.as_ref())),
        _ => None,
    });
    let id = controls
        .clone()
        .find(|(el, id)| *id == name && el.focused().is_some())
        .or_else(|| {
            // A focusable container also holds the text: of those around the first one
            // drawn, the innermost is the control that shows it.
            let texts = test_support::texts(w);
            let shown = texts.iter().filter(|t| t.visible() && t.text() == name);
            shown.into_iter().find_map(|text| {
                let around = controls
                    .clone()
                    .filter(|(el, _)| el.focused().is_some() && text.path().starts_with(el.path()));
                around.max_by_key(|(el, _)| el.path().len())
            })
        })
        .map(|(_, id)| id)
        .ok_or_else(|| format!("el control {name} no está en la pantalla"))?;
    press(w, c, id)?;
    if let Some(value) = fill {
        w.press("ctrl-a", c);
        w.press("backspace", c);
        for (index, line) in value.split('\n').enumerate() {
            if index > 0 {
                w.press("enter", c);
            }
            w.input(line, c);
        }
    }
    Ok(())
}
