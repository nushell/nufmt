match {a: 1, b: 2} { {a: $x, # a
    b: $y}   if   ($x   >   0) => $x, _ => 0 }
match 1 {
    $a   if   (
        # guard comment
        $a > 0
    ) => 1
    _ => 0
}
match [1 2] {
    # before the arm
    [$a, # first
    $b]   =>   $a # after the arm
    _ => 0
}
match 1 {
    $a # before if
    if $a > 0 => 1
    _ => 0
}
