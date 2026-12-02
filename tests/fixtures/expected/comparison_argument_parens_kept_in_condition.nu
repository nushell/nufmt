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
