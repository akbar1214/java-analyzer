import java.util.function.*;
class ExplicitMethodRefWitnesses {
    static class B { <T extends Number> B(T x) {} }
    static class Z { <T extends Number> Z() {} }
    static class V { <T extends Number> V(T... values) {} }
    static class O {
        <T> O(T x) {}
        /*@concreteCtor*/O(String x) {}
    }
    static <T extends Number> T one(T x) { return x; }
    static <T extends Number> T zero() { return null; }
    static <T> T any() { return null; }
    static <T> T pick(T x) { return x; }
    static String /*@concretePick*/pick(String x) { return x; }
    static <T extends Number> T varargs(T... xs) { return xs[0]; }
    Function<Integer,B> goodCtor = B::<Integer>new;
    Function<String,B> badCtor1 = /*@badCtor1*/B::<String>new;
    Function<String,B> badCtor2 = /*@badCtor2*/B::<Integer>new;
    Function<Integer,B> badCtor3 = /*@badCtor3*/B::<Integer,Long>new;
    Supplier<Z> badCtor4 = /*@badCtor4*/Z::<String>new;
    Supplier<Z> goodZ = Z::<Integer>new;
    Function<String,O> concrete = O::<Integer,Long>/*@ctorRef*/new;
    Function<Integer,V> goodVarCtor = V::<Integer>new;
    Function<Integer[],V> goodVarArrayCtor = V::<Integer>new;
    Function<String,V> badVarCtor = /*@badVarCtor*/V::<Integer>new;
    Supplier<V> badVarBound = /*@badVarBound*/V::<String>new;
    Function<Integer,Integer> good = ExplicitMethodRefWitnesses::<Integer>one;
    Function<String,String> badBound = /*@badBound*/ExplicitMethodRefWitnesses::<String>one;
    Supplier<Number> badBoundZero = /*@badBoundZero*/ExplicitMethodRefWitnesses::<String>zero;
    Function<String,Integer> badParam = /*@badParam*/ExplicitMethodRefWitnesses::<Integer>one;
    Supplier<String> badReturn = /*@badReturn*/ExplicitMethodRefWitnesses::<Integer>any;
    Supplier<Number> goodReturn = ExplicitMethodRefWitnesses::<Integer>any;
    Function<String,String> nonGeneric = ExplicitMethodRefWitnesses::<Integer,Long>/*@pickRef*/pick;
    Function<Integer,Integer> goodVar = ExplicitMethodRefWitnesses::<Integer>varargs;
    Function<Integer[],Integer> goodVarArray = ExplicitMethodRefWitnesses::<Integer>varargs;
    Function<String,Integer> badVar = /*@badVar*/ExplicitMethodRefWitnesses::<Integer>varargs;
}
//? diag type-mismatch badCtor1
//? diag type-mismatch badCtor2
//? diag type-mismatch badCtor3
//? diag type-mismatch badCtor4
//? diag type-mismatch badVarCtor
//? diag type-mismatch badVarBound
//? diag type-mismatch badBound
//? diag type-mismatch badBoundZero
//? diag type-mismatch badParam
//? diag type-mismatch badReturn
//? diag type-mismatch badVar
//? def ctorRef -> concreteCtor
//? def pickRef -> concretePick
//? diag exact
