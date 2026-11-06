//! The chart of the 分流策略 page: it draws the flows and answers the mouse.
//!
//! The chart is the application's own, because the library's chart only
//! answers the mouse over a node — a thin bar at the edge of the diagram — and
//! a flow is what the eye goes to. Here the layout is computed once and used
//! both for painting and for the mouse, so a node, its name and the flow
//! between two nodes all answer the pointer.
//!
//! The layout itself comes from the library's sankey layout, so the diagram
//! looks the way it should: the nodes are stacked in columns and the flows are
//! the bands between them.

use std::rc::Rc;

use gpui_kit::component::plot::label::{
    measure_text_width, truncate_text_to_width, PlotLabel, Text, TEXT_GAP, TEXT_SIZE,
};
use gpui_kit::component::plot::shape::{
    sankey_link_path, Sankey, SankeyAlign, SankeyGraph, SankeyLink, SankeyLinkLayout,
    SankeyValueScale,
};
use gpui_kit::component::plot::tooltip::Tooltip;
use gpui_kit::component::plot::{origin_point, Plot, PlotElement, PlotHover, TooltipState};
use gpui_kit::component::ActiveTheme as _;
use gpui_kit::*;

/// The share of the width one side's labels may take, so a long name is
/// truncated instead of eating into the flows.
const SIDE_LABEL_RATIO: f32 = 0.2;

/// The share of the height the labels above the middle columns may take.
const VERTICAL_MARGIN_RATIO: f32 = 0.6;

/// How much the flows that are not hovered fade, as a share of their opacity.
const HOVER_DIM: f32 = 0.7;

/// How much the nodes that are not hovered fade.
const NODE_DIM: f32 = 0.45;

/// A node of the chart.
#[derive(Clone, Debug)]
pub struct ChartNode {
    /// The text drawn next to the node.
    pub label: String,
    /// The line drawn above the label.
    pub value: Option<String>,
    /// The colour of the node and of the flows that start or end at it.
    pub color: Hsla,
    /// The title of the tooltip.
    pub tooltip_title: String,
    /// The label of the tooltip's row.
    pub tooltip_name: String,
    /// The text of the tooltip's row. Several lines are one line each.
    pub tooltip_value: String,
}

/// A flow between two nodes.
#[derive(Clone, Debug)]
pub struct ChartLink {
    /// The index of the node the flow starts at.
    pub source: usize,
    /// The index of the node the flow ends at.
    pub target: usize,
    /// How much the flow carries.
    pub value: f64,
    /// The title of the tooltip.
    pub tooltip_title: String,
    /// The label of the tooltip's row.
    pub tooltip_name: String,
    /// The text of the tooltip's row.
    pub tooltip_value: String,
}

/// One line of a node's label.
#[derive(Clone, Debug)]
struct LabelLine {
    text: SharedString,
    color: Hsla,
    font_size: f32,
}

impl LabelLine {
    /// The height the line takes.
    fn height(&self) -> f32 {
        self.font_size + TEXT_GAP
    }
}

/// The placement of the diagram for one frame.
struct Layout {
    /// The placed graph: the nodes and the flows between them.
    graph: SankeyGraph,
    /// How many columns the graph has.
    layer_count: usize,
    /// The label lines of every node.
    labels: Vec<Vec<LabelLine>>,
    /// The room the names of the first column take on the left.
    left: f32,
    /// The room the names of the last column take on the right.
    right: f32,
    /// The width every node's name takes.
    label_widths: Vec<f32>,
}

/// What the pointer is over.
#[derive(Clone, Copy, Debug)]
enum Hovered {
    /// A node, by its index.
    Node(usize),
    /// A flow, by its index.
    Link(usize),
}

/// The diagram of the policy, drawn and hovered.
pub struct FlowChart {
    nodes: Vec<ChartNode>,
    links: Vec<ChartLink>,
    node_width: f32,
    node_padding: f32,
    link_opacity: f32,
    min_link_width: f32,
    label_gap: f32,
    id: ElementId,
    /// The placement of the last frame.
    layout: Option<Rc<Layout>>,
    /// What the pointer was over last.
    hover: Option<Hovered>,
    /// How far the hover has faded in.
    hover_progress: f32,
}

impl FlowChart {
    /// A chart of the nodes and the flows between them.
    pub fn new(nodes: Vec<ChartNode>, links: Vec<ChartLink>) -> Self {
        Self {
            nodes,
            links,
            node_width: 10.,
            node_padding: 16.,
            link_opacity: 0.45,
            min_link_width: 1.,
            label_gap: 6.,
            id: ElementId::CodeLocation(*std::panic::Location::caller()),
            layout: None,
            hover: None,
            hover_progress: 0.,
        }
    }

    /// Name the chart, so its hover state is its own.
    pub fn id(mut self, id: impl Into<ElementId>) -> Self {
        self.id = id.into();
        self
    }

    /// The opacity of the flows.
    pub fn link_opacity(mut self, opacity: f32) -> Self {
        self.link_opacity = opacity;
        self
    }

    /// The label lines of every node.
    fn node_labels(&self, cx: &App) -> Vec<Vec<LabelLine>> {
        let foreground = cx.theme().foreground;
        let muted = cx.theme().muted_foreground;
        self.nodes
            .iter()
            .map(|node| {
                let mut lines = Vec::new();
                if let Some(value) = &node.value {
                    lines.push(LabelLine {
                        text: SharedString::from(value.clone()),
                        color: foreground,
                        font_size: TEXT_SIZE,
                    });
                }
                lines.push(LabelLine {
                    text: SharedString::from(node.label.clone()),
                    color: muted,
                    font_size: TEXT_SIZE,
                });
                lines
            })
            .collect()
    }

    /// Places the graph and works out the room the labels need.
    fn place(
        &self,
        bounds: Bounds<Pixels>,
        labels: Vec<Vec<LabelLine>>,
        window: &mut Window,
    ) -> Option<Layout> {
        let width = bounds.size.width.as_f32();
        let height = bounds.size.height.as_f32();
        let links: Vec<SankeyLink> = self
            .links
            .iter()
            .map(|link| SankeyLink::new(link.source, link.target, link.value))
            .collect();
        let sankey = Sankey::new()
            .node_width(self.node_width)
            .node_padding(self.node_padding)
            .node_align(SankeyAlign::Justify)
            .iterations(6)
            .value_scale(SankeyValueScale::Linear);
        let topology = sankey.topology(self.nodes.len(), &links).ok()?;
        let layer_count = topology.layer_count();

        // How wide every name is.
        let label_widths: Vec<f32> = labels
            .iter()
            .map(|lines| {
                lines
                    .iter()
                    .map(|line| measure_text_width(&line.text, px(line.font_size), window))
                    .fold(0f32, f32::max)
            })
            .collect();

        // The names beside the first and the last column need room of their own.
        let mut left = 0f32;
        let mut right = 0f32;
        for node in &topology.nodes {
            if node.layer != 0 && node.layer + 1 != layer_count {
                continue;
            }
            let width = label_widths[node.index];
            if node.layer == 0 {
                left = left.max(width + self.label_gap);
            } else {
                right = right.max(width + self.label_gap);
            }
        }
        let side_cap = width * SIDE_LABEL_RATIO;
        left = left.min(side_cap);
        right = right.min(side_cap);

        // The names above the middle columns need a band of their own.
        let mut top = 0f32;
        if layer_count > 2 {
            for node in &topology.nodes {
                if node.layer == 0 || node.layer + 1 == layer_count {
                    continue;
                }
                let block: f32 = labels[node.index].iter().map(LabelLine::height).sum();
                if block > 0. {
                    top = top.max(block + TEXT_GAP);
                }
            }
        }
        let mut bottom = TEXT_GAP;
        let max_vertical = height * VERTICAL_MARGIN_RATIO;
        if top + bottom > max_vertical {
            let k = max_vertical / (top + bottom);
            top *= k;
            bottom *= k;
        }

        let graph = sankey
            .extent(
                left,
                top,
                (width - right).max(left + 1.),
                (height - bottom).max(top + 1.),
            )
            .layout_from(topology);
        Some(Layout {
            graph,
            layer_count,
            labels,
            left,
            right,
            label_widths,
        })
    }

    /// Whether the pointer is over a node or over its name.
    fn node_hit(&self, layout: &Layout, index: usize, x: f32, y: f32) -> bool {
        let node = &layout.graph.nodes[index];
        let in_bar =
            (node.x0..=node.x1).contains(&x) && (node.y0..=node.y1.max(node.y0 + 1.)).contains(&y);
        if in_bar {
            return true;
        }
        // The name beside the node belongs to it as well.
        let is_first = node.layer == 0;
        let is_last = node.layer + 1 == layout.layer_count;
        if !is_first && !is_last {
            return false;
        }
        let label = layout.label_widths.get(index).copied().unwrap_or(0.);
        if label <= 0. {
            return false;
        }
        let in_row = (node.y0..=node.y1.max(node.y0 + 1.)).contains(&y);
        if !in_row {
            return false;
        }
        if is_first {
            let end = node.x0 - self.label_gap;
            x >= end - label && x <= end
        } else {
            let start = node.x1 + self.label_gap;
            x >= start && x <= start + label
        }
    }

    /// Whether the pointer is over a flow.
    fn link_hit(&self, layout: &Layout, index: usize, x: f32, y: f32) -> bool {
        let link = &layout.graph.links[index];
        let source = &layout.graph.nodes[link.source];
        let target = &layout.graph.nodes[link.target];
        let (sx, tx) = (source.x1, target.x0);
        if x < sx.min(tx) - 2. || x > sx.max(tx) + 2. {
            return false;
        }
        // The flow is a band: its middle is a curve, so the point at the
        // pointer's x is looked up on that curve.
        let t = curve_parameter(sx, tx, x);
        let (center, half) = ribbon_at(link, t, self.min_link_width);
        (y - center).abs() <= half
    }

    /// Whether the flow at `index` is part of what is hovered.
    fn link_is_hovered(&self, index: usize) -> bool {
        match self.hover {
            None => true,
            Some(Hovered::Node(node)) => {
                self.links[index].source == node || self.links[index].target == node
            }
            Some(Hovered::Link(link)) => link == index,
        }
    }

    /// Whether the node at `index` is part of what is hovered.
    fn node_is_hovered(&self, index: usize) -> bool {
        match self.hover {
            None => true,
            Some(Hovered::Node(node)) => {
                index == node
                    || self.links.iter().any(|link| {
                        (link.source == node && link.target == index)
                            || (link.target == node && link.source == index)
                    })
            }
            Some(Hovered::Link(link)) => {
                let link = &self.links[link];
                index == link.source || index == link.target
            }
        }
    }

    /// The opacity of the flow at `index`.
    fn link_opacity_at(&self, index: usize) -> f32 {
        if self.link_is_hovered(index) {
            return self.link_opacity;
        }
        self.link_opacity * (1. - HOVER_DIM * self.hover_progress)
    }

    /// The opacity of the node at `index`.
    fn node_opacity_at(&self, index: usize) -> f32 {
        if self.node_is_hovered(index) {
            return 1.;
        }
        1. - (1. - NODE_DIM) * self.hover_progress
    }
}

/// The parameter on the curve of a flow at the given x.
///
/// The x of the curve grows with the parameter, so a few steps of bisection
/// find it.
fn curve_parameter(source_x: f32, target_x: f32, x: f32) -> f32 {
    let mut low = 0f32;
    let mut high = 1f32;
    for _ in 0..24 {
        let middle = (low + high) / 2.;
        if ribbon_x(source_x, target_x, middle) < x {
            low = middle;
        } else {
            high = middle;
        }
    }
    (low + high) / 2.
}

/// The x of the middle of a flow at the given parameter.
fn ribbon_x(source_x: f32, target_x: f32, t: f32) -> f32 {
    let middle_x = (source_x + target_x) / 2.;
    let u = 1. - t;
    u * u * u * source_x
        + 3. * u * u * t * middle_x
        + 3. * u * t * t * middle_x
        + t * t * t * target_x
}

/// The middle of a flow at the given parameter, and half its width there.
fn ribbon_at(link: &SankeyLinkLayout, t: f32, min_width: f32) -> (f32, f32) {
    let u = 1. - t;
    let y = u * u * u * link.y0
        + 3. * u * u * t * link.y0
        + 3. * u * t * t * link.y1
        + t * t * t * link.y1;
    let source_width = link.source_width.max(min_width);
    let target_width = link.target_width.max(min_width);
    let width = source_width + (target_width - source_width) * t;
    (y, width / 2.)
}

impl Plot for FlowChart {
    fn prepaint(
        &mut self,
        bounds: Bounds<Pixels>,
        window: &mut Window,
        cx: &mut App,
    ) -> Vec<AnyElement> {
        self.layout = None;
        let width = bounds.size.width.as_f32();
        let height = bounds.size.height.as_f32();
        if self.nodes.is_empty() || self.links.is_empty() || width <= 0. || height <= 0. {
            return vec![];
        }
        let labels = self.node_labels(cx);
        let Some(layout) = self.place(bounds, labels, window) else {
            return vec![];
        };
        self.layout = Some(Rc::new(layout));
        vec![]
    }

    fn paint(&mut self, bounds: Bounds<Pixels>, window: &mut Window, cx: &mut App) {
        let Some(layout) = self.layout.clone() else {
            return;
        };
        let Layout {
            graph,
            layer_count,
            labels,
            left,
            right,
            label_widths: _,
        } = &*layout;
        let width = bounds.size.width.as_f32();
        let height = bounds.size.height.as_f32();

        // The flows first, under the nodes.
        for (index, link) in graph.links.iter().enumerate() {
            if link.value <= 0. {
                continue;
            }
            let source = &graph.nodes[link.source];
            let target = &graph.nodes[link.target];
            let Some(path) =
                sankey_link_path(source, target, link, self.min_link_width, bounds.origin)
            else {
                continue;
            };
            let opacity = self.link_opacity_at(index);
            window.paint_path(
                path,
                linear_gradient(
                    90.,
                    linear_color_stop(self.nodes[link.source].color.opacity(opacity), 0.),
                    linear_color_stop(self.nodes[link.target].color.opacity(opacity), 1.),
                ),
            );
        }

        // The nodes.
        for node in &graph.nodes {
            let node_bounds = Bounds::from_corners(
                origin_point(px(node.x0), px(node.y0), bounds.origin),
                origin_point(px(node.x1), px(node.y1.max(node.y0 + 1.)), bounds.origin),
            );
            let color = self.nodes[node.index]
                .color
                .opacity(self.node_opacity_at(node.index));
            window.paint_quad(fill(node_bounds, color));
        }

        // The names.
        let mut texts = Vec::new();
        for node in &graph.nodes {
            let lines = &labels[node.index];
            if lines.is_empty() {
                continue;
            }
            let is_first = node.layer == 0;
            let is_last = node.layer + 1 == *layer_count;
            let (x, align, max_width) = if is_first {
                (
                    node.x0 - self.label_gap,
                    TextAlign::Right,
                    (*left - self.label_gap).max(0.),
                )
            } else if is_last {
                (
                    node.x1 + self.label_gap,
                    TextAlign::Left,
                    (*right - self.label_gap).max(0.),
                )
            } else {
                let center = (node.x0 + node.x1) / 2.;
                let edge = 2. * center.min(width - center);
                (center, TextAlign::Center, edge)
            };
            let block: f32 = lines.iter().map(LabelLine::height).sum();
            let mut y = if is_first || is_last {
                ((node.y0 + node.y1) / 2. - block / 2.)
                    .min(height - block)
                    .max(0.)
            } else {
                node.y0 - block - TEXT_GAP
            };
            for line in lines {
                let font_size = px(line.font_size);
                let text = truncate_text_to_width(&line.text, font_size, max_width, window);
                texts.push(
                    Text::new(text, point(px(x), px(y)), line.color)
                        .font_size(font_size)
                        .align(align),
                );
                y += line.height();
            }
        }
        PlotLabel::new(texts).paint(&bounds, window, cx);
    }

    fn id(&self) -> Option<ElementId> {
        Some(self.id.clone())
    }

    fn tooltip_state(
        &self,
        position: Point<Pixels>,
        _bounds: Bounds<Pixels>,
        _cx: &App,
    ) -> Option<TooltipState> {
        let layout = self.layout.as_ref()?;
        let (x, y) = (position.x.as_f32(), position.y.as_f32());
        // A node and its name come first: they are the smaller targets.
        for index in 0..layout.graph.nodes.len() {
            if self.node_hit(layout, index, x, y) {
                return Some(TooltipState::new(index, position, vec![]));
            }
        }
        // Then the flows between them.
        for index in 0..layout.graph.links.len() {
            if self.link_hit(layout, index, x, y) {
                return Some(TooltipState::new(
                    self.nodes.len() + index,
                    position,
                    vec![],
                ));
            }
        }
        None
    }

    fn hover(&mut self, hover: Option<&PlotHover>, _window: &mut Window, _cx: &mut App) {
        self.hover_progress = hover.map(|hover| hover.progress()).unwrap_or(0.);
        self.hover = hover.map(|hover| {
            let index = hover.state().index;
            if index < self.nodes.len() {
                Hovered::Node(index)
            } else {
                Hovered::Link(index - self.nodes.len())
            }
        });
    }

    fn tooltip(
        &self,
        state: &TooltipState,
        cursor: Point<Pixels>,
        bounds: Bounds<Pixels>,
        _window: &mut Window,
        _cx: &mut App,
    ) -> Option<AnyElement> {
        let index = state.index;
        let (title, name, value, color) = if index < self.nodes.len() {
            let node = &self.nodes[index];
            (
                node.tooltip_title.clone(),
                node.tooltip_name.clone(),
                node.tooltip_value.clone(),
                node.color,
            )
        } else {
            let link = &self.links[index - self.nodes.len()];
            (
                link.tooltip_title.clone(),
                link.tooltip_name.clone(),
                link.tooltip_value.clone(),
                self.nodes[link.source].color,
            )
        };
        Some(
            Tooltip::new(cursor, bounds.size)
                .gap(px(8.))
                .title(title)
                .row(color, name, value)
                .into_any_element(),
        )
    }
}

impl IntoElement for FlowChart {
    type Element = PlotElement<Self>;

    fn into_element(self) -> Self::Element {
        PlotElement::new(self)
    }
}

#[cfg(test)]
mod tests {
    // The parent's glob import brings in `gpui_kit::*`, whose `test` module
    // shadows the built-in `#[test]` attribute, so the imports are explicit.
    use super::{curve_parameter, ribbon_at, ribbon_x};
    use gpui_kit::component::plot::shape::{Sankey, SankeyLink};

    /// A placed flow between two nodes.
    fn placed_flow() -> gpui_kit::component::plot::shape::SankeyGraph {
        Sankey::new()
            .node_width(10.)
            .extent(0., 0., 100., 100.)
            .layout(2, &[SankeyLink::new(0, 1, 1.)])
            .unwrap()
    }

    #[test]
    fn the_parameter_finds_the_x_on_the_curve() {
        // The curve runs from the source's x to the target's x.
        let t = curve_parameter(100., 300., 200.);
        assert!((ribbon_x(100., 300., t) - 200.).abs() < 0.5, "{t}");
    }

    #[test]
    fn the_parameter_is_at_the_ends_when_the_x_is_there() {
        assert!(curve_parameter(100., 300., 100.) < 0.01);
        assert!(curve_parameter(100., 300., 300.) > 0.99);
    }

    #[test]
    fn the_middle_of_a_flow_goes_from_one_end_to_the_other() {
        let graph = placed_flow();
        let link = &graph.links[0];
        let (start, half) = ribbon_at(link, 0., 1.);
        assert_eq!(start, link.y0);
        assert_eq!(half, link.source_width / 2.);
        let (end, half) = ribbon_at(link, 1., 1.);
        assert_eq!(end, link.y1);
        assert_eq!(half, link.target_width / 2.);
    }

    #[test]
    fn a_thin_flow_is_never_thinner_than_the_minimum() {
        let graph = placed_flow();
        let link = &graph.links[0];
        let (_, half) = ribbon_at(link, 0., 100.);
        assert!(half >= 50., "the minimum width wins");
    }
}
