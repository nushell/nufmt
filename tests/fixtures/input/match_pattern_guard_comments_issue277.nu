match 1 {
    {a: $x, # a
    b: $y}   if   ($x   >   0) => $x
    $a   if   $a == # guard comment
    1 => 1
    [$a, # first
    $b]   =>   $a
    $a # before if
    if $a > 0 => 1
    _ => 0
}
