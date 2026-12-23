use mytypes.nu *

def area [r: Rectangle, rs: list<Rectangle>] {
    $r
}

def grow []: Rectangle -> Rectangle {
    1
}

def block-param [x: block] {
    $x
}

def nested-unknown [pr: record<
    a: int
    b: Nope
  >] {
    $pr
}
