// No `export`: a script as Qt has them. Nothing writes `step`, so it is a
// constant to the Rust.
var step = 3;

function next(x) {
    return x + step;
}
