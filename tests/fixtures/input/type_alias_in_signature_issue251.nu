type Rectangle = record<width: int, height: int>

def print-area [rect: Rectangle] {
  print ($rect.width * $rect.height)
}

def enlarge []: Rectangle -> Rectangle {
  $in
}

def merge [...rects: Rectangle] {
  $rects
}

def typed-any [x: int]: nothing -> any {
  $x
}

def default-with-colon [pad: string = "12:30"]: int -> any {
  $pad
}

def flag-and-any [--flag: int]: nothing -> any {
  $flag
}

def optional-alias [r?: Rectangle] {
  $r
}

def flag-alias [--rect: Rectangle, --opt: any] {
  $rect
}

def nested-alias [rs: list<Rectangle>] {
  $rs
}

def written-any [p: any, q: any] {
  $p
}

def spaced-io []: nothing  ->   any {
}

def mixed-io [x]: int  ->  Rectangle {
  $x
}

def multi-line []: [
    nothing -> any
    int -> Rectangle
  ] {
  1
}

def record-io []: Rectangle -> record<r: int, g: int> {
  {r: 1, g: 2}
}

def spaced-comma []: [int -> Rectangle , string -> Rectangle] { 1 }

def attached-comma []: [nothing -> record<a: int>, string -> Rectangle] { 1 }

def table-comma []: [nothing -> table<a: int>, string -> Rectangle] { 1 }

def four-aliases [a: Rectangle, b: Rectangle, c: Rectangle, d: Rectangle] {
  $a
}

def leading-comma []: [nothing -> Rectangle ,string -> Rectangle] { 1 }

def glued-comma []: [nothing -> Rectangle,string -> Rectangle] { 1 }

def two-level-close []: [nothing -> list<record<x: int>>, string -> Rectangle] { 1 }

def internal-and-attached []: [nothing -> record<a: int, b: int>, string -> Rectangle] { 1 }

def glued-after-record []: [nothing -> record<x: int>,string -> Rectangle] { 1 }

def glued-after-nested []: [nothing -> list<record<x: int>>,string -> Rectangle] { 1 }

def glued-after-table []: [nothing -> table<x: int>,string -> Rectangle] { 1 }

def spaced-builtin [x: record<a:int,b:string>, --y: list< int >] {
  $x
}

def multi-line-record [pr: record<
    branch: string
    title: string
  >] {
  $pr
}

def multi-line-builtin [pr: record<
    a: list
    b: int
  >] {
  $pr
}

module shapes {
  type R = record<a: int>
  export def f [r: R]: R -> R { $r }
}

def outer [] {
  type S = record<b: int>
  def inner [r: S, --s: S] { $r }
}

type Hidden = record<x: int>

def before-hide [h: Hidden] { $h }

hide Hidden

type A = record<a: int>
type B = record<b: int>
type C = record<c: int>

def pairs-without-commas []: [int -> A string -> B nothing -> C] { 1 }

def pairs-without-commas-more []: [int -> A, string -> B nothing -> C float -> A] { 1 }

def nested-in-every-composite [a: record<r:Rectangle,rs: list<Rectangle>>, --b: oneof<Rectangle, int>, ...c: table<r: Rectangle>]: list<Rectangle> -> record<r: Rectangle> { $a }

def completer-and-default [r: Rectangle@[a b], s: Rectangle = {width: 1, height: 2}] { $r }

def multi-line-sides []: [
    int -> record<
        r: Rectangle
        n: int
    >
    string
    -> Rectangle
] { 1 }

type Any = record<x: int>

def alias-named-any [a: Any, b: any] { $a }

def path-sides []: path -> directory { $in }

def quoted-column-side []: record<"a b": int> -> nothing { }

def unknown-names [a: Nope, b: list<Nope>, c: block, d: closure()] { }

def column-without-type [r: record<a, b: Rectangle>] { $r }

def colon-without-types [r: Rectangle] : { $r }
