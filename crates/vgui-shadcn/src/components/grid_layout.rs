//! Dashboard grid presentation using shadcn surface and selection tokens.

use gpui::AnyElement;
use vgui::css;
use vgui_base::components::grid_layout::grid_layout as base_grid;

pub use vgui_base::components::grid_layout::{
    grid_drag_handle, grid_rows, move_area, normalize, reflowed, resize_area, GridArea,
    GridCompaction, GridController, GridEvent, GridItem, GridLayout, GridLayoutProps, GridMetrics,
    GridStyles,
};

fn styles() -> GridStyles {
    GridStyles {
        root: css! {
            width: 100%;
        },
        item: css! {
            background: var(--card);
            color: var(--card-foreground);
            border-width: 1px;
            border-style: solid;
            border-color: var(--border);
            border-radius: var(--radius);
            overflow: hidden;
        },
        selected: css! {
            border-color: var(--primary);
        },
        dragging: css! {
            opacity: 0.85;
            border-color: var(--primary);
        },
        placeholder: css! {
            background: var(--accent);
            opacity: 0.55;
            border-width: 1px;
            border-style: dashed;
            border-color: var(--primary);
            border-radius: var(--radius);
        },
        resize_handle: css! {
                cursor: pointer;
        },
    }
}

/// Render a styled grid. All behavior and state remain in `vgui-base`.
pub fn grid_layout(props: GridLayoutProps) -> AnyElement {
    base_grid(GridLayoutProps {
        styles: styles(),
        ..props
    })
}

/// Construct styled props with the shadcn defaults.
pub fn grid_layout_props(controller: GridController, items: Vec<GridItem>) -> GridLayoutProps {
    GridLayoutProps {
        styles: styles(),
        ..GridLayoutProps::new(controller, items)
    }
}
