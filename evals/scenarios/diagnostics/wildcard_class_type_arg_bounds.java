import java.util.List;

class WildcardBounds {
    static class Box<T extends Number> {}
    Box</*@upper*/? extends String> badUpper;
    Box</*@lower*/? super String> badLower;
    Box</*@object*/? super Object> badObject;
    Box<? extends Integer> goodInteger;
    Box<? extends CharSequence> goodInterface;
    Box<? extends Object> goodObject;
    Box<? super Integer> goodLower;
    Box<?> goodAny;
    Box<? extends Runnable> goodRunnable;

    static class Text<T extends String> {}
    Text</*@final*/? extends Runnable> badFinal;
    Text<? extends CharSequence> goodParentInterface;
    Text</*@textlower*/? super CharSequence> badTextLower;
    Text<? super String> goodText;

    interface I<T> {}
    interface A extends I<String> {}
    interface B extends I<Integer> {}
    interface X {}
    interface Y {}
    static class IA<T extends A> {}
    IA</*@inherited*/? extends B> badInheritedInterface;
    IA<? extends Y> goodIntersection;

    static class Lists<T extends List<String>> {}
    Lists</*@rawlower*/? super List> badRawLower;
    Lists</*@listlower*/? super List<Integer>> badGenericLower;
    Lists<? extends List> goodRawUpper;
    Lists</*@listupper*/? extends List<Integer>> badGenericUpper;
    Lists<? extends List<? extends CharSequence>> goodGenericUpper;

    static class Pair<T, U extends T> {}
    Pair<Number, /*@dependent*/? super String> badDependent;
    Pair<int[], /*@primitivearray*/? extends String[]> badPrimitiveArray;
    Pair<String[], ? extends Object[]> goodArraySuper;
    Pair<X[], ? extends Y[]> goodInterfaceArrays;
    Pair<? super Number, ? super Integer> goodCapturedLower;
    Pair<? super Integer, ? extends Object> goodCapturedUpper;
    Pair<? extends Number, ? extends Object> goodCapturedObject;
    Pair<List<?>, ? super List<String>> goodDependentNestedWildcard;
    Box</*@arrayclass*/? extends int[]> badArrayClass;
    static class SerializableBox<T extends java.io.Serializable> {}
    SerializableBox<? extends int[]> goodSerializable;
    SerializableBox<? super String[]> goodArrayLower;
    static class RunnableBox<T extends Runnable> {}
    RunnableBox</*@arrayinterface*/? extends int[]> badArrayInterface;
    RunnableBox</*@arraylower*/? super int[]> badArrayLower;

    static class Intersection<T extends Number & Runnable> {}
    Intersection</*@intersection*/? extends Integer> badFinalIntersection;
    Intersection<? extends Number> goodNonFinalIntersection;

    Box</*@nestedlower*/? super List<?>> badNestedLower;
    Text</*@nestedupper*/? extends List<?>> badNestedUpper;
    Box<? extends List<?>> goodNestedIntersection;
    Lists</*@anylower*/? super List<?>> badAnyLower;
    Lists<? extends List<?>> goodAnyUpper;
    Lists<? extends List<? super String>> goodLowerWildcardUpper;
    static class NumericLists<T extends List<? extends Number>> {}
    NumericLists</*@rawbounded*/? super List> badRawBounded;
    NumericLists</*@nestedbadlower*/? super List<? super Integer>> badNestedLower2;
    NumericLists</*@anynum*/? super List<?>> badNumericAny;
    NumericLists<? super List<? extends Integer>> goodNestedLower;
    NumericLists<? extends List<? super Integer>> goodOverlappingWildcards;
    NumericLists</*@disjointwild*/? extends List<? extends String>> badDisjointWildcards;

}
//? diag type-arg-out-of-bounds upper
//? diag type-arg-out-of-bounds lower
//? diag type-arg-out-of-bounds object
//? diag type-arg-out-of-bounds final
//? diag type-arg-out-of-bounds textlower
//? diag type-arg-out-of-bounds inherited
//? diag type-arg-out-of-bounds rawlower
//? diag type-arg-out-of-bounds listlower
//? diag type-arg-out-of-bounds listupper
//? diag type-arg-out-of-bounds dependent
//? diag type-arg-out-of-bounds primitivearray
//? diag type-arg-out-of-bounds arrayclass
//? diag type-arg-out-of-bounds arrayinterface
//? diag type-arg-out-of-bounds arraylower
//? diag type-arg-out-of-bounds intersection
//? diag exact
//? diag only type-arg-out-of-bounds
//? diag type-arg-out-of-bounds nestedlower
//? diag type-arg-out-of-bounds nestedupper
//? diag type-arg-out-of-bounds anylower
//? diag type-arg-out-of-bounds rawbounded
//? diag type-arg-out-of-bounds nestedbadlower
//? diag type-arg-out-of-bounds anynum
//? diag type-arg-out-of-bounds disjointwild
