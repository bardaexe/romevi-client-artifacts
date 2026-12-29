// Copyright (c) 2026 ROME VI and the ROME VI contributors.
// SPDX-License-Identifier: GPL-3.0-or-later

//! What an external framework shows through the overlay (`larp_hle::romevi_host`, the exports
//! `romevi_ui_v1` and `romevi_ui_bitmap_v1`): a picture or rows of text in the middle, and a
//! status picture in the bottom right corner. Opaque, and drawn over the layer's own panels.

use larp_overlay::text::{Face, TextStyle, baseline, fit as fit_text};
use larp_overlay::{Canvas, Picture, Point, Rect, Size, Theme};

use super::bitmap::Bitmap;
use super::fit::Fit;
use super::places::{Place, external_shown, hide_external, show_external};

/// What a row of text is, which sets its height and its look.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RowKind {
    Plain,
    /// The panel's title.
    Title,
    /// A line of text at twice the size.
    Head,
    /// The row the framework's cursor is on.
    Selected,
    /// Text in the accent colour.
    Value,
    /// A line across, without text.
    Rule,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TextRow {
    pub kind: RowKind,
    pub text: String,
}

/// One external view: what is shown, and where.
pub(super) enum View {
    Middle(Bitmap),
    Status(Bitmap),
    Text(Vec<TextRow>),
}

/// Lengths of the text panel, in pixels of an output 1080 rows high.
const REFERENCE_HEIGHT: f32 = 1080.0;
const TEXT_WIDTH: f32 = 1240.0;
const MARGIN: f32 = 20.0;
const TEXT_INDENT: f32 = 24.0;
const CORNER_RADIUS: f32 = 6.0;
const BODY: TextStyle = TextStyle::new(Face::Regular, 18.0);
const HEAD: TextStyle = TextStyle::new(Face::Heading, 34.0);
const TITLE: TextStyle = TextStyle::new(Face::Heading, 20.0);

/// Between the status picture and the output's edges, in its pixels.
const STATUS_INSET: u32 = 16;

/// Windows' DPI for a scale of 100 %.
const DPI_AT_100_PERCENT: u32 = 96;

impl RowKind {
    fn height(self) -> f32 {
        match self {
            Self::Title => 34.0,
            Self::Rule => 12.0,
            Self::Head => 52.0,
            Self::Plain | Self::Selected | Self::Value => 26.0,
        }
    }
}

/// The text panel's size before scaling.
fn text_size(rows: &[TextRow]) -> Size {
    let rows = rows.iter().map(|row| row.kind.height()).sum::<f32>();
    Size::new(TEXT_WIDTH, 2.0 * MARGIN + rows)
}

/// Where the text panel is on an output, and its scale. `None` for an output without a size.
fn text_fit(rows: &[TextRow], (width, height): (u32, u32)) -> Option<Fit> {
    if width == 0 || height == 0 {
        return None;
    }
    let size = text_size(rows);
    let scale = (height as f32 / REFERENCE_HEIGHT)
        .min(width as f32 / size.width)
        .min(height as f32 / size.height);
    let drawn = |length: f32| (length * scale).round().max(1.0) as u32;
    Some(Fit {
        x: width.saturating_sub(drawn(size.width)) / 2,
        y: height.saturating_sub(drawn(size.height)) / 2,
        scale,
        most: size.width,
    })
}

fn draw_text(rows: &[TextRow], theme: &Theme, scale: f32) -> Picture {
    let size = text_size(rows);
    let mut canvas = Canvas::new(size, scale, theme.bg);
    let across = Rect::new(MARGIN / 2.0, 0.0, size.width - MARGIN, 0.0);
    let room = size.width - TEXT_INDENT - MARGIN;
    let mut top = MARGIN;
    for row in rows {
        let height = row.kind.height();
        let (style, colour) = match row.kind {
            RowKind::Title => (TITLE, theme.fg),
            RowKind::Head => (HEAD, theme.fg),
            RowKind::Value => (BODY, theme.accent),
            RowKind::Plain | RowKind::Selected | RowKind::Rule => (BODY, theme.fg),
        };
        match row.kind {
            RowKind::Selected => {
                canvas.fill(
                    Rect {
                        y: top,
                        height,
                        ..across
                    },
                    theme.surface,
                );
                canvas.fill(
                    Rect {
                        y: top,
                        height,
                        width: 3.0,
                        ..across
                    },
                    theme.accent,
                );
            }
            RowKind::Rule => canvas.fill(
                Rect {
                    y: top + height / 2.0,
                    height: 1.0,
                    ..across
                },
                theme.line,
            ),
            _ => {}
        }
        if row.kind != RowKind::Rule {
            let at = Point::new(TEXT_INDENT, baseline(top + height / 2.0, style));
            canvas.text(at, &fit_text(&row.text, style, room), style, colour);
        }
        top += height;
    }
    canvas.finish(CORNER_RADIUS)
}

/// The row at `y` (before scaling) of the text panel.
fn row_at(rows: &[TextRow], y: f32) -> Option<usize> {
    let mut top = MARGIN;
    rows.iter().position(|row| {
        let here = (top..top + row.kind.height()).contains(&y);
        top += row.kind.height();
        here
    })
}

impl View {
    /// The view for an output of `size`, and where it goes; `None` if it does not fit.
    pub(super) fn draw(&self, size: (u32, u32), theme: &Theme) -> Option<(Picture, Fit)> {
        let at = |x, y| Fit {
            x,
            y,
            scale: 1.0,
            most: 1.0,
        };
        match self {
            Self::Middle(bitmap) => {
                let picture = bitmap.picture(size)?;
                let x = size.0.checked_sub(picture.width)? / 2;
                let y = size.1.checked_sub(picture.height)? / 2;
                Some((picture, at(x, y)))
            }
            Self::Status(bitmap) => {
                let picture = bitmap.picture(size)?;
                let x = size.0.checked_sub(picture.width + STATUS_INSET)?;
                let y = size.1.checked_sub(picture.height + STATUS_INSET)?;
                Some((picture, at(x, y)))
            }
            Self::Text(rows) => {
                let fit = text_fit(rows, size)?;
                Some((draw_text(rows, theme, fit.scale), fit))
            }
        }
    }
}

/// Shows an external RGB24 picture in the middle from the next present on: `width` x `height`
/// pixels laid out for a client area of `viewport`, scaled to the output. False if its sizes are
/// refused.
pub fn show_bitmap(width: u32, height: u32, viewport: (u32, u32), rgb: &[u8]) -> bool {
    let Some(bitmap) = Bitmap::new(width, height, viewport, rgb) else {
        return false;
    };
    show_external(Place::Framework, View::Middle(bitmap));
    true
}

/// [`show_bitmap`] in the bottom right corner, beside whatever the middle shows.
pub fn show_status_bitmap(width: u32, height: u32, viewport: (u32, u32), rgb: &[u8]) -> bool {
    let Some(bitmap) = Bitmap::new(width, height, viewport, rgb) else {
        return false;
    };
    show_external(Place::Status, View::Status(bitmap));
    true
}

/// Shows rows of text in the middle, in place of the picture there.
pub fn show_text(rows: Vec<TextRow>) {
    show_external(Place::Framework, View::Text(rows));
}

/// Shows nothing of the framework's in the middle from the next present on.
pub fn hide_middle() {
    hide_external(Place::Framework);
}

/// Shows no status picture from the next present on.
pub fn hide_status() {
    hide_external(Place::Status);
}

/// The window's DPI, for an external UI's layout.
pub fn ui_dpi() -> u32 {
    crate::host::shown_dpi().unwrap_or(DPI_AT_100_PERCENT)
}

/// The row of the framework's text under the pointer at (`x`, `y`) of a `width` x `height`
/// output, if text shows there.
pub fn text_row_at(x: u32, y: u32, width: u32, height: u32) -> Option<usize> {
    external_shown(Place::Framework, |view| {
        let View::Text(rows) = view else { return None };
        let fit = text_fit(rows, (width, height))?;
        let at = Point::new(
            (x as f32 - fit.x as f32) / fit.scale,
            (y as f32 - fit.y as f32) / fit.scale,
        );
        (0.0..TEXT_WIDTH)
            .contains(&at.x)
            .then(|| row_at(rows, at.y))?
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn rows() -> Vec<TextRow> {
        [
            RowKind::Title,
            RowKind::Plain,
            RowKind::Rule,
            RowKind::Selected,
        ]
        .map(|kind| TextRow {
            kind,
            text: "Text".into(),
        })
        .to_vec()
    }

    #[test]
    fn text_fits_every_output_and_its_rows_follow_the_pointer() {
        let theme = Theme::parse("");
        for output in [(1280, 720), (1920, 1080), (3440, 1440), (640, 480)] {
            let (picture, fit) = View::Text(rows()).draw(output, &theme).unwrap();
            assert!(picture.width + fit.x <= output.0 && picture.height + fit.y <= output.1);
        }
        assert_eq!(row_at(&rows(), 0.0), None);
        assert_eq!(row_at(&rows(), MARGIN + 1.0), Some(0));
        assert_eq!(
            row_at(&rows(), MARGIN + RowKind::Title.height() + 1.0),
            Some(1)
        );
        assert_eq!(row_at(&rows(), 1000.0), None);
    }

    #[test]
    fn pictures_go_to_the_middle_and_the_corner() {
        let theme = Theme::parse("");
        let bitmap = || Bitmap::new(2, 2, (100, 100), &[7; 12]).unwrap();
        let (_, middle) = View::Middle(bitmap()).draw((100, 100), &theme).unwrap();
        assert_eq!((middle.x, middle.y), (49, 49));
        let (_, status) = View::Status(bitmap()).draw((100, 100), &theme).unwrap();
        assert_eq!(
            (status.x, status.y),
            (100 - 2 - STATUS_INSET, 100 - 2 - STATUS_INSET)
        );
        assert!(View::Status(bitmap()).draw((10, 10), &theme).is_none());
    }
}
