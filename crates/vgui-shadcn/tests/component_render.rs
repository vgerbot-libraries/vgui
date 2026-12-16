use gpui::IntoElement;
use vgui_shadcn::prelude::*;

#[test]
#[cfg(not(target_family = "wasm"))]
fn render_all_new_components() {
    apply_theme(false);
    let mut app = gpui::TestAppContext::single();
    let (_view, cx) = app.add_window_view(|window, cx| {
        vgui::VguiRoot::new(cx, window.window_handle(), || {
            // tag: closable variant exercises the close-button branch
            Tag {
                variant: TagVariant::Default,
                label: String::from("new"),
                closable: true,
                on_close: Box::new(|_: &mut gpui::App| {}),
            }
            .into_any_element();

            // breadcrumb: first entry is a link, last is current page
            Breadcrumb {
                items: vec![
                    (
                        String::from("Home"),
                        Some(Box::new(|_: &mut gpui::App| {}) as Box<dyn Fn(&mut gpui::App)>),
                    ),
                    (String::from("Docs"), None),
                ],
            }
            .into_any_element();

            // pagination at a middle page exercises the ellipsis window
            vgui_shadcn::components::pagination::Pagination {
                page: 5,
                page_count: 20,
                on_change: Box::new(|_: usize, _: &mut gpui::App| {}),
            }
            .into_any_element();

            // rating: interactive and read-only
            Rating {
                value: 3.0,
                count: 5,
                on_change: Some(Box::new(|_: usize, _: &mut gpui::App| {})),
            }
            .into_any_element();
            Rating {
                value: 2.4,
                count: 5,
                on_change: None,
            }
            .into_any_element();

            // toolbar + separator
            Toolbar { children: vec![] }.into_any_element();
            ToolbarSeparator {}.into_any_element();

            // group box
            GroupBox {
                title: String::from("Group"),
                children: vec![],
            }
            .into_any_element();

            // description list
            DescriptionList {
                title: Some(String::from("Details")),
                items: vec![(String::from("Name"), "Ada".to_string().into_any_element())],
            }
            .into_any_element();

            // button group
            ButtonGroup { children: vec![] }.into_any_element();

            // toggle pressed
            Toggle {
                pressed: true,
                on_toggle: Box::new(|_: bool, _: &mut gpui::App| {}),
                children: vec![],
            }
            .into_any_element();

            Checkbox {
                checked: false,
                indeterminate: true,
                disabled: false,
                accessibility_label: Some("Accept".to_string()),
                on_change: Box::new(|_: bool, _: &mut gpui::App| {}),
                children: vec!["Accept".to_string().into_any_element()],
            }
            .into_any_element();

            Radio {
                checked: true,
                disabled: false,
                accessibility_label: None::<String>,
                on_change: Box::new(|_: bool, _: &mut gpui::App| {}),
                children: vec!["One".to_string().into_any_element()],
            }
            .into_any_element();
            radio_group(
                Some("one".to_string()),
                vec![RadioOption {
                    value: "one".to_string(),
                    label: "One".to_string(),
                    disabled: false,
                }],
                false,
                gpui::accesskit::Orientation::Vertical,
                Box::new(|_: String, _: &mut gpui::App| {}),
            )
            .into_any_element();

            toggle_group(
                vec![true, false],
                true,
                false,
                false,
                Box::new(|_: Vec<bool>, _: &mut gpui::App| {}),
                vec![],
            )
            .into_any_element();

            Accordion {
                items: vec![AccordionItem {
                    title: "Section".to_string().into_any_element(),
                    content: "Details".to_string().into_any_element(),
                    disabled: false,
                }],
                open: vec![0],
                multiple: false,
                disabled: false,
                on_open_change: Box::new(|_: Vec<usize>, _: &mut gpui::App| {}),
            }
            .into_any_element();

            AlertDialog {
                open: false,
                on_close: Box::new(|_: &mut gpui::App| {}),
                children: vec!["Alert".to_string().into_any_element()],
            }
            .into_any_element();
            AlertDialogTitle {
                children: vec!["Title".to_string().into_any_element()],
            }
            .into_any_element();
            AlertDialogDescription {
                children: vec!["Description".to_string().into_any_element()],
            }
            .into_any_element();
            AlertDialogAction {
                on_click: Box::new(|_: &mut gpui::App| {}),
                children: vec!["Continue".to_string().into_any_element()],
            }
            .into_any_element();
            AlertDialogCancel {
                on_click: Box::new(|_: &mut gpui::App| {}),
                children: vec!["Cancel".to_string().into_any_element()],
            }
            .into_any_element();

            Link {
                href: Some("https://example.com".to_string()),
                disabled: false,
                on_activate: None,
                children: vec!["Example".to_string().into_any_element()],
            }
            .into_any_element();

            Avatar {
                initials: "JD".to_string(),
                size: 32.0,
                src: None::<String>,
            }
            .into_any_element();
            AvatarGroup {
                avatars: vec![AvatarData {
                    initials: "JD".to_string(),
                    src: None,
                }],
                size: 32.0,
                limit: 3,
                ellipsis: true,
            }
            .into_any_element();

            Empty {
                children: vec![EmptyHeader {
                    children: vec![
                        EmptyMedia {
                            children: vec!["◌".to_string().into_any_element()],
                        }
                        .into_any_element(),
                        EmptyTitle {
                            children: vec!["No results".to_string().into_any_element()],
                        }
                        .into_any_element(),
                        EmptyDescription {
                            children: vec!["Try another search.".to_string().into_any_element()],
                        }
                        .into_any_element(),
                    ],
                }
                .into_any_element()],
            }
            .into_any_element();
            EmptyContent {
                children: vec!["Action".to_string().into_any_element()],
            }
            .into_any_element();

            clipboard("value", Some("Copy".to_string()), None).into_any_element();
            ProgressCircle {
                value: 6.0,
                max: 10.0,
                size: 32.0,
            }
            .into_any_element();
            gpui::Empty
        })
    });
    cx.update(|window, cx| {
        let _ = window.draw(cx);
    });
}

#[test]
fn render_toast_viewport() {
    use vgui_shadcn::components::{Toast, ToastVariant, ToastViewport};

    vgui::__test_enter_render_scope();
    apply_theme(false);

    // default + destructive entries, the latter with a description
    ToastViewport {
        toasts: vec![
            Toast::new(1, "Saved"),
            Toast::new(2, "Failed")
                .description("disk full")
                .destructive(),
        ],
        on_dismiss: Box::new(|_: u64, _: &mut gpui::App| {}),
    }
    .into_any_element();

    // empty stack also renders without error
    ToastViewport {
        toasts: vec![],
        on_dismiss: Box::new(|_: u64, _: &mut gpui::App| {}),
    }
    .into_any_element();

    let _ = ToastVariant::Default;
}
