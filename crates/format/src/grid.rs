//! Grid primitives. Everything in a dungeon sits on a square grid with whole
//! coordinates: x grows to the right, y grows downward. A `Point` names
//! either a square or the grid corner at that square's top-left; which one is
//! always clear from context.

use std::fmt;
use std::ops::{Add, Mul, Sub};
use std::str::FromStr;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct Point {
    // y first so that sorted points run row by row.
    pub y: i32,
    pub x: i32,
}

impl Point {
    pub const fn new(x: i32, y: i32) -> Self {
        Point { x, y }
    }

    /// The four squares sharing an edge with this one.
    pub fn neighbours(self) -> [Point; 4] {
        [
            self + Point::new(1, 0),
            self + Point::new(-1, 0),
            self + Point::new(0, 1),
            self + Point::new(0, -1),
        ]
    }
}

impl Add for Point {
    type Output = Point;
    fn add(self, other: Point) -> Point {
        Point::new(self.x + other.x, self.y + other.y)
    }
}

impl Sub for Point {
    type Output = Point;
    fn sub(self, other: Point) -> Point {
        Point::new(self.x - other.x, self.y - other.y)
    }
}

impl Mul<i32> for Point {
    type Output = Point;
    fn mul(self, factor: i32) -> Point {
        Point::new(self.x * factor, self.y * factor)
    }
}

impl fmt::Display for Point {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        write!(f, "{},{}", self.x, self.y)
    }
}

/// `3,4`
impl FromStr for Point {
    type Err = String;
    fn from_str(word: &str) -> Result<Self, String> {
        let invalid = || format!("`{word}` is not a point like `3,4`");
        let (x, y) = word.split_once(',').ok_or_else(invalid)?;
        Ok(Point::new(
            x.parse().map_err(|_| invalid())?,
            y.parse().map_err(|_| invalid())?,
        ))
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Size {
    pub width: i32,
    pub height: i32,
}

/// `8x6`
impl FromStr for Size {
    type Err = String;
    fn from_str(word: &str) -> Result<Self, String> {
        let invalid = || format!("`{word}` is not a size like `8x6` (both at least 1)");
        let (width, height) = word.split_once('x').ok_or_else(invalid)?;
        let size = Size {
            width: width.parse().map_err(|_| invalid())?,
            height: height.parse().map_err(|_| invalid())?,
        };
        if size.width < 1 || size.height < 1 {
            return Err(invalid());
        }
        Ok(size)
    }
}

/// `r4`: the radius of a circle, in squares.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Radius(pub i32);

impl FromStr for Radius {
    type Err = String;
    fn from_str(word: &str) -> Result<Self, String> {
        word.strip_prefix('r')
            .and_then(|digits| digits.parse().ok())
            .filter(|radius| *radius > 0)
            .map(Radius)
            .ok_or_else(|| format!("`{word}` is not a radius like `r4`"))
    }
}

/// A rectangle of whole squares.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Rect {
    pub origin: Point,
    pub size: Size,
}

impl Rect {
    pub fn new(origin: Point, size: Size) -> Self {
        Rect { origin, size }
    }

    pub fn left(&self) -> i32 {
        self.origin.x
    }

    pub fn top(&self) -> i32 {
        self.origin.y
    }

    /// One past the last column.
    pub fn right(&self) -> i32 {
        self.origin.x + self.size.width
    }

    /// One past the last row.
    pub fn bottom(&self) -> i32 {
        self.origin.y + self.size.height
    }

    pub fn contains(&self, square: Point) -> bool {
        (self.left()..self.right()).contains(&square.x)
            && (self.top()..self.bottom()).contains(&square.y)
    }

    /// Every square, row by row.
    pub fn squares(&self) -> impl Iterator<Item = Point> + use<> {
        let (columns, rows) = (self.left()..self.right(), self.top()..self.bottom());
        rows.flat_map(move |y| columns.clone().map(move |x| Point::new(x, y)))
    }

    /// The smallest rectangle covering all the squares; `None` if there are none.
    pub fn around(squares: impl IntoIterator<Item = Point>) -> Option<Rect> {
        squares
            .into_iter()
            .fold(None, |bounds: Option<Rect>, square| {
                let single = Rect::new(
                    square,
                    Size {
                        width: 1,
                        height: 1,
                    },
                );
                Some(bounds.map_or(single, |bounds| bounds.union(&single)))
            })
    }

    pub fn union(&self, other: &Rect) -> Rect {
        let (left, top) = (self.left().min(other.left()), self.top().min(other.top()));
        let (right, bottom) = (
            self.right().max(other.right()),
            self.bottom().max(other.bottom()),
        );
        Rect::new(
            Point::new(left, top),
            Size {
                width: right - left,
                height: bottom - top,
            },
        )
    }

    /// Grown by `margin` squares on every side.
    pub fn grow(&self, margin: i32) -> Rect {
        Rect::new(
            self.origin + Point::new(-margin, -margin),
            Size {
                width: self.size.width + 2 * margin,
                height: self.size.height + 2 * margin,
            },
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_values() {
        assert_eq!("3,-4".parse(), Ok(Point::new(3, -4)));
        assert_eq!(
            "8x6".parse(),
            Ok(Size {
                width: 8,
                height: 6
            })
        );
        assert_eq!("r4".parse(), Ok(Radius(4)));
        assert!("3".parse::<Point>().is_err());
        assert!("0x6".parse::<Size>().is_err());
        assert!("4".parse::<Radius>().is_err());
    }

    #[test]
    fn rect_squares_run_row_by_row() {
        let rect = Rect::new(
            Point::new(1, 1),
            Size {
                width: 2,
                height: 2,
            },
        );
        let squares: Vec<Point> = rect.squares().collect();
        assert_eq!(
            squares,
            [
                Point::new(1, 1),
                Point::new(2, 1),
                Point::new(1, 2),
                Point::new(2, 2)
            ]
        );
        assert_eq!(Rect::around(squares), Some(rect));
    }
}
