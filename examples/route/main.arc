meadow where {
    stop = |name, next| arcanum { name: name, next: next },
    meadow = stop("Meadow", harbor),
    harbor = stop("Harbor", meadow),
}
