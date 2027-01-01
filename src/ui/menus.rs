//! The menu bar.

use super::*;
use crate::shell::Shell;

pub fn menus(me: &Entity<App>, shell: &Entity<Shell>) -> Vec<Menu> {
    let s = *shell;
    let page = |a: &App| a.has_page;
    let device = |d: Device| move |a: &App| a.device == d;
    vec![
        // The standard application menu, with the update check where Mac apps have it.
        Menu::new("Cambiar")
            .standard("About Cambiar", "", "orderFrontStandardAboutPanel:")
            .item("Check for Updates…", "", shell, move |_: &mut Shell, _, cx| crate::update::check(s, true, cx))
            .separator()
            .services()
            .separator()
            .standard("Hide Cambiar", "cmd-h", "hide:")
            .standard("Hide Others", "alt-cmd-h", "hideOtherApplications:")
            .standard("Show All", "", "unhideAllApplications:")
            .separator()
            .standard("Quit Cambiar", "cmd-q", "terminate:"),
        Menu::new("File")
            .item("New Tab", "cmd-t", shell, move |shell: &mut Shell, _, cx| shell.new_tab(s, cx))
            .item("Open Your Site…", "cmd-o", me, |a: &mut App, _, cx| a.choose_site(cx))
            .item("Open Location…", "cmd-l", me, |_: &mut App, _, cx| cx.focus("address"))
            .separator()
            .item("Close Tab", "cmd-w", shell, move |shell: &mut Shell, _, cx| shell.close(shell.current, s, cx))
            .title(shell, |shell: &Shell| if shell.tabs.len() > 1 { "Close Tab" } else { "Close Window" }.into()),
        Menu::edit(),
        Menu::new("View")
            .item("Only the Page", "cmd-\\", me, |a: &mut App, _, _| a.toggle_only_page()).checked(me, |a: &App| a.only_page())
            .separator()
            .item("Panel", "ctrl-cmd-s", me, |a: &mut App, _, _| a.toggle_panel()).checked(me, |a: &App| a.show_panel)
            .item("Type Settings", "ctrl-cmd-i", me, |a: &mut App, _, _| a.toggle_inspector()).checked(me, |a: &App| a.show_inspector)
            .separator()
            .item("Text", "alt-cmd-1", me, |a: &mut App, _, _| (a.section, a.show_panel) = (Section::Text, true))
            .item("Pairings", "alt-cmd-2", me, |a: &mut App, _, _| (a.section, a.show_panel) = (Section::Pairings, true))
            .item("Code", "alt-cmd-3", me, |a: &mut App, _, _| (a.section, a.show_panel) = (Section::Code, true)),
        Menu::new("Type")
            .item("Entire Site", "cmd-1", me, |a: &mut App, _, _| a.select("site"))
            .item("Headlines", "cmd-2", me, |a: &mut App, _, _| a.select("head")).enabled(me, |a: &App| a.pane().slot("head").is_some())
            .item("Body Text", "cmd-3", me, |a: &mut App, _, _| a.select("body")).enabled(me, |a: &App| a.pane().slot("body").is_some())
            .separator()
            .item("Previous Font", "alt-cmd-up", me, |a: &mut App, _, cx| a.step_font(-1, cx))
            .item("Next Font", "alt-cmd-down", me, |a: &mut App, _, cx| a.step_font(1, cx))
            .separator()
            .item("Select Text on Page", "shift-cmd-p", me, |a: &mut App, _, _| a.set_picking(!a.picking)).enabled(me, page)
            .separator()
            .item("Bigger", "cmd-=", me, |a: &mut App, _, cx| a.nudge_size(1.0, cx))
            .item("Smaller", "cmd--", me, |a: &mut App, _, cx| a.nudge_size(-1.0, cx))
            .separator()
            .item("Restore Original", "", me, |a: &mut App, _, cx| a.restore(Some(&a.selected.clone()), cx)).enabled(me, |a: &App| a.pane().choices.changed(&a.selected))
            .item("Restore All", "", me, |a: &mut App, _, cx| a.restore(None, cx)).enabled(me, |a: &App| a.changed())
            .separator()
            .item("Show Code", "cmd-e", me, |a: &mut App, _, _| (a.section, a.show_panel, a.code_shows_agent) = (Section::Code, true, false))
            .item("Connect an AI Agent…", "", me, |a: &mut App, _, _| (a.section, a.show_panel, a.code_shows_agent) = (Section::Code, true, true)),
        Menu::new("Page")
            .item("Reload", "cmd-r", me, |a: &mut App, _, cx| a.reload(cx)).enabled(me, page)
            .item("Back", "cmd-[", me, |a: &mut App, _, _| a.back()).enabled(me, |a: &App| a.pane().state.can_go_back)
            .item("Forward", "cmd-]", me, |a: &mut App, _, _| a.forward()).enabled(me, |a: &App| a.pane().state.can_go_forward)
            .separator()
            .item("Desktop", "ctrl-cmd-1", me, |a: &mut App, _, _| a.set_device(Device::Desktop)).checked(me, device(Device::Desktop))
            .item("Tablet", "ctrl-cmd-2", me, |a: &mut App, _, _| a.set_device(Device::Tablet)).checked(me, device(Device::Tablet))
            .item("Mobile", "ctrl-cmd-3", me, |a: &mut App, _, _| a.set_device(Device::Mobile)).checked(me, device(Device::Mobile))
            .item("Custom Width…", "ctrl-cmd-4", me, |a: &mut App, _, cx| a.open_widths(true, cx)).checked(me, |a: &App| matches!(a.device, Device::Custom(_)))
            .separator()
            .item("Compare Pairings", "shift-cmd-c", me, |a: &mut App, _, _| a.toggle_compare()).checked(me, |a: &App| a.comparing()).enabled(me, page)
            .item("Add Pairing", "shift-cmd-n", me, |a: &mut App, _, _| a.add_pane()).enabled(me, |a: &App| a.has_page && a.panes.len() < MAX_PANES)
            .item("Remove Pairing", "", me, |a: &mut App, _, _| a.remove_pane(a.active)).enabled(me, |a: &App| a.comparing())
            .item("Next Pairing", "alt-cmd-right", me, |a: &mut App, _, _| a.next_pairing(1)).enabled(me, |a: &App| a.comparing())
            .item("Previous Pairing", "alt-cmd-left", me, |a: &mut App, _, _| a.next_pairing(a.panes.len() - 1)).enabled(me, |a: &App| a.comparing())
            .separator()
            .submenu(Kind::ALL.into_iter().fold(Menu::new("Take Screenshot"), |m, (kind, title, _)| {
                m.item(title, "", me, move |a: &mut App, _, cx| a.screenshot(kind, cx)).enabled(me, page)
            }))
            .separator()
            .item("Rescan Text", "shift-cmd-r", me, |a: &mut App, _, _| a.rescan()).enabled(me, page),
        Menu::new("Window")
            .standard("Minimize", "cmd-m", "performMiniaturize:")
            .standard("Zoom", "", "performZoom:")
            .separator()
            .item("Show Next Tab", "ctrl-tab", shell, move |shell: &mut Shell, _, cx| shell.step(1, s, cx)).enabled(shell, |shell: &Shell| shell.tabs.len() > 1)
            .item("Show Previous Tab", "ctrl-shift-tab", shell, move |shell: &mut Shell, _, cx| shell.step(shell.tabs.len() - 1, s, cx)).enabled(shell, |shell: &Shell| shell.tabs.len() > 1)
            .separator()
            .standard("Bring All to Front", "", "arrangeInFront:")
            .windows_list(),
        Menu::new("Help")
            .item("Welcome to Cambiar", "", shell, |shell: &mut Shell, _, cx| shell.welcome(cx))
            .item("What’s New in Cambiar", "", shell, |shell: &mut Shell, _, cx| shell.news(cx))
            .help_search(),
    ]
}
