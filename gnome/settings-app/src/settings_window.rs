//! Settings window: sidebar of sections (General, Dock, Island, …) beside the chosen page; pages follow core events.

use std::rc::Rc;

use adw::prelude::*;
use dp_client::Event;

use crate::settings_core::{events, Ctx};
use crate::settings_rows::{Page, Reload};
use crate::{
    settings_clipboard, settings_dock, settings_general, settings_island, settings_menubar,
    settings_tiles, settings_unlock, settings_widgets,
};

/// Which page an event refreshes.
fn page_for(e: &Event) -> &'static [&'static str] {
    match e {
        Event::ModuleChanged(_) => &["general", "unlock"],
        Event::PresetState(_) => &["general", "dock", "island", "menubar"],
        Event::DockState(_) => &["dock"],
        Event::IslandState(_) | Event::LyricsSource(_) => &["island"],
        Event::MenubarItems(_) => &["menubar"],
        Event::TilesState(_) => &["tiles"],
        Event::WidgetsState(_) => &["widgets"],
        Event::UnlockState(_) => &["unlock"],
        Event::ClipboardState(_)
        | Event::ClipboardCleared(_)
        | Event::ClipboardAdded(_)
        | Event::ClipboardRemoved(_) => &["clipboard"],
        _ => &[],
    }
}

pub fn build(app: &adw::Application, open: Option<&str>) -> adw::ApplicationWindow {
    let window = adw::ApplicationWindow::builder()
        .application(app)
        .title("DockPlus Settings")
        .default_width(900)
        .default_height(640)
        .width_request(360)
        .height_request(300)
        .build();
    let toasts = adw::ToastOverlay::new();
    let ctx = Ctx {
        window: window.clone(),
        toasts: toasts.clone(),
        quiet_until: Default::default(),
    };

    let pages: Vec<Page> = vec![
        settings_general::page(&ctx),
        settings_dock::page(&ctx),
        settings_island::page(&ctx),
        settings_menubar::page(&ctx),
        settings_tiles::page(&ctx),
        settings_widgets::page(&ctx),
        settings_clipboard::page(&ctx),
        settings_unlock::page(&ctx),
    ];

    let stack = gtk::Stack::new();
    let list = gtk::ListBox::new();
    list.add_css_class("navigation-sidebar");
    for p in &pages {
        stack.add_titled(&p.widget, Some(p.key), p.title);
        let row = gtk::Box::builder()
            .spacing(12)
            .margin_top(6)
            .margin_bottom(6)
            .margin_start(6)
            .build();
        row.append(&gtk::Image::from_icon_name(p.icon));
        row.append(&gtk::Label::new(Some(p.title)));
        list.append(&row);
    }

    let content_header = adw::HeaderBar::new();
    let content_view = adw::ToolbarView::new();
    content_view.add_top_bar(&content_header);
    content_view.set_content(Some(&stack));
    let content = adw::NavigationPage::builder()
        .title("General")
        .child(&content_view)
        .build();

    let side_view = adw::ToolbarView::new();
    side_view.add_top_bar(&adw::HeaderBar::new());
    side_view.set_content(Some(&gtk::ScrolledWindow::builder().child(&list).build()));
    let sidebar = adw::NavigationPage::builder()
        .title("DockPlus")
        .child(&side_view)
        .build();

    let split = adw::NavigationSplitView::builder()
        .sidebar(&sidebar)
        .content(&content)
        .build();
    // Narrow windows show one pane at a time.
    let bp = adw::Breakpoint::new(adw::BreakpointCondition::new_length(
        adw::BreakpointConditionLengthType::MaxWidth,
        600.0,
        adw::LengthUnit::Sp,
    ));
    bp.add_setter(&split, "collapsed", Some(&true.to_value()));
    window.add_breakpoint(bp);
    toasts.set_child(Some(&split));
    window.set_content(Some(&toasts));

    let reloads: Rc<Vec<(&'static str, &'static str, Reload)>> = Rc::new(
        pages
            .iter()
            .map(|p| (p.key, p.title, p.reload.clone()))
            .collect(),
    );
    {
        let (stack, content, split, reloads) = (
            stack.clone(),
            content.clone(),
            split.clone(),
            reloads.clone(),
        );
        list.connect_row_selected(move |_, row| {
            let Some(row) = row else { return };
            let (key, title, reload) = &reloads[row.index() as usize];
            stack.set_visible_child_name(key);
            content.set_title(title);
            reload();
            split.set_show_content(true);
        });
    }
    {
        let (stack, reloads) = (stack.clone(), reloads.clone());
        let ctx = ctx.clone();
        events(move |e| {
            if ctx.echoing() {
                return;
            }
            let keys = page_for(&e);
            let shown = stack.visible_child_name().unwrap_or_default();
            for (key, _, reload) in reloads.iter() {
                if keys.contains(key) && shown.as_str() == *key {
                    reload();
                }
            }
        });
    }
    let first = open
        .and_then(|k| reloads.iter().position(|(key, _, _)| *key == k))
        .unwrap_or(0);
    list.select_row(list.row_at_index(first as i32).as_ref());
    window
}
