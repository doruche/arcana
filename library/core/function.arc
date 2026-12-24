{
    identity: |x| x,
    constant: |value| |ignored| value,
    compose: |f, g| |x| f(g(x)),
    flip: |f| |x, y| f(y, x),
}
