# Comparison arguments of calls nested in an `if` condition keep their
# parentheses. Stripping them turns the comparison into extra positional
# arguments and the file stops parsing.

def expect [name: string, got, want] {
    $got == $want
}

let value = 2

if (expect "equal" (($value) == 1) true) {
    print ok
} else {
    print bad
}

if (expect "chain" (($value) == 2 and (1 + 1) == 2) true) {
    print ok
} else {
    print bad
}

# A call that wraps across lines keeps the comparison parentheses too.

if ((expect
    "a long name for the check that pushes the whole call past the line width"
    (($value) == 1)
    true
)) { print ok }

# An external call in a condition keeps them as well.

if (^echo (($value) == 2) | str contains "true") {
    print ok
} else {
    print no
}
