// SPDX-License-Identifier: GPL-3.0-or-later
//! Independent, fixed-geometry presentation masks for street pieces.

use crate::{Error, Result};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Shape {
    Empty, Full, Upper, Lower, Left, Right, Diamond,
    UpperLeft, UpperRight, LowerLeft, LowerRight, UnderLeft, UnderRight, OverLeft, OverRight,
    Cut { slope: i32, offset: i32, inverse: bool },
}

impl Shape {
    fn name(self) -> String {
        if let Self::Cut { slope, offset, inverse } = self {
            return format!("cut_{slope}_{offset}_{}", if inverse { 'b' } else { 'a' });
        }
        match self {
            Self::Empty => "empty", Self::Full => "full", Self::Upper => "upper", Self::Lower => "lower",
            Self::Left => "left", Self::Right => "right", Self::Diamond => "diamond",
            Self::UpperLeft => "upper_left", Self::UpperRight => "upper_right",
            Self::LowerLeft => "lower_left", Self::LowerRight => "lower_right",
            Self::UnderLeft => "under_left", Self::UnderRight => "under_right",
            Self::OverLeft => "over_left", Self::OverRight => "over_right",
            Self::Cut { .. } => unreachable!(),
        }.to_owned()
    }
    fn parse(name: &str) -> Option<Self> {
        if let Some(rest) = name.strip_prefix("cut_") {
            let mut fields = rest.split('_');
            let slope: i32 = fields.next()?.parse().ok()?;
            let offset: i32 = fields.next()?.parse().ok()?;
            let inverse = match fields.next()? { "a" => false, "b" => true, _ => return None };
            if fields.next().is_some() || ![-2, -1, 1, 2].contains(&slope) || !(-32..=96).contains(&offset) || offset % 8 != 0 { return None; }
            return Some(Self::Cut { slope, offset, inverse });
        }
        Some(match name {
            "empty" => Self::Empty, "full" => Self::Full, "upper" => Self::Upper, "lower" => Self::Lower,
            "left" => Self::Left, "right" => Self::Right, "diamond" => Self::Diamond,
            "upper_left" => Self::UpperLeft, "upper_right" => Self::UpperRight,
            "lower_left" => Self::LowerLeft, "lower_right" => Self::LowerRight,
            "under_left" => Self::UnderLeft, "under_right" => Self::UnderRight,
            "over_left" => Self::OverLeft, "over_right" => Self::OverRight,
            _ => return None,
        })
    }
    pub fn contains(self, x: usize, y: usize) -> bool {
        if x >= 32 || y >= 32 { return false; }
        match self {
            Self::Empty => false, Self::Full => true, Self::Upper => y < 16, Self::Lower => y >= 16,
            Self::Left => x < 16, Self::Right => x >= 16,
            Self::Diamond => (2 * x as i32 - 31).abs() + (2 * y as i32 - 31).abs() <= 32,
            Self::UpperLeft => 2*y < x, Self::UpperRight => 2*y < 31-x,
            Self::LowerLeft => 2*y >= x+32, Self::LowerRight => 2*y >= 63-x,
            Self::UnderLeft => 2*y >= x, Self::UnderRight => 2*y >= 31-x,
            Self::OverLeft => 2*y < x+32, Self::OverRight => 2*y < 63-x,
            Self::Cut { slope, offset, inverse } => ((2 * y as i32 - slope * x as i32) < offset) != inverse,
        }
    }
}

pub fn parse(text: &str, count: usize) -> Result<Vec<Shape>> {
    let mut out = Vec::new();
    for line in text.lines() {
        let (id, name) = line.split_once('\t').ok_or_else(|| Error::Invalid("street mask: expected ID and shape".into()))?;
        let id = id.parse::<usize>().map_err(|_| Error::Invalid("street mask: invalid ID".into()))?;
        if id != out.len() || id >= count { return Err(Error::Invalid("street mask: missing, duplicate or out-of-range ID".into())); }
        out.push(Shape::parse(name).ok_or_else(|| Error::Invalid("street mask: unknown shape".into()))?);
    }
    if out.len() != count { return Err(Error::Invalid("street mask: wrong number of entries".into())); }
    Ok(out)
}

pub fn write(shapes: &[Shape]) -> String {
    shapes.iter().enumerate().map(|(id, s)| format!("{id}\t{}\n", s.name())).collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn shape_round_trip_and_validation() {
        let shapes = [Shape::Empty, Shape::Full, Shape::Diamond, Shape::Cut { slope: -2, offset: 8, inverse: false }];
        assert_eq!(parse(&write(&shapes), 4).unwrap(), shapes);
        assert!(parse("0\tcut_3_8_a\n", 1).is_err());
        assert!(parse("0\tfull\n0\tempty\n", 2).is_err());
        assert!(parse("0\tunknown\n", 1).is_err());
        assert!(parse("0\tfull\n", 2).is_err());
    }
    #[test]
    fn primitives_have_expected_pixel_counts() {
        let cases = [(Shape::Empty,0), (Shape::Full,1024), (Shape::Upper,512), (Shape::Lower,512),
            (Shape::Left,512), (Shape::Right,512), (Shape::Diamond,544),
            (Shape::UpperLeft,256), (Shape::UpperRight,256), (Shape::LowerLeft,256), (Shape::LowerRight,256),
            (Shape::UnderLeft,768), (Shape::UnderRight,768), (Shape::OverLeft,768), (Shape::OverRight,768),
            (Shape::Cut { slope: 1, offset: 0, inverse: false },256),
            (Shape::Cut { slope: 1, offset: 0, inverse: true },768)];
        for (shape, expected) in cases {
            let count = (0..32).flat_map(|y| (0..32).map(move |x| (x,y))).filter(|&(x,y)| shape.contains(x,y)).count();
            assert_eq!(count, expected, "{shape:?}");
        }
    }
}
