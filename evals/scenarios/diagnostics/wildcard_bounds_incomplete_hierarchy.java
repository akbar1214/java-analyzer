class MissingParent extends /*@missing*/UnknownBase {}
class IncompleteWildcardBounds {
    static class Numeric<T extends Number> {}
    static class Uncertain<T extends MissingParent> {}
    Numeric<? extends MissingParent> maybeUpper;
    Numeric<? super MissingParent> maybeLower;
    Uncertain<? extends String> maybeDeclaredBound;
}
//? diag unresolved-type missing
//? diag exact
//? diag only type-arg-out-of-bounds
