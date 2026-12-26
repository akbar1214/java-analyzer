import java.util.function.*;
import java.util.*;
class ExplicitReferenceStaticBounds<X> {
    static class C { <U extends Number> C(U x) {} }
    static <T extends Number> T zero() { return null; }
    static <T> T any() { return null; }
    static <T extends Comparable<? super T>> T max(T x) { return x; }
    static <T extends List<? extends Number>> T lists(T x) { return x; }
    <T extends X> T id(T x) { return x; }
    Supplier<String> badRet = /*@badRet*/ExplicitReferenceStaticBounds::<Integer>any;
    Supplier<Number> badBound = /*@badBound*/ExplicitReferenceStaticBounds::<String>zero;
    Supplier<Number> goodBound = ExplicitReferenceStaticBounds::<Integer>zero;
    Function<Object,Object> badF = /*@badF*/ExplicitReferenceStaticBounds::<Object>max;
    Function<String,String> goodF = ExplicitReferenceStaticBounds::<String>max;
    Function<List<String>,List<String>> badNested = /*@badNested*/ExplicitReferenceStaticBounds::<List<String>>lists;
    Function<List<Integer>,List<Integer>> goodNested = ExplicitReferenceStaticBounds::<List<Integer>>lists;
    Function<List<? extends Number>,List<? extends Number>> goodWildcard = ExplicitReferenceStaticBounds::<List<? extends Number>>lists;
    Function<List<? extends Number>,List<? extends Number>> badWildcardBound = /*@badWildcardBound*/ExplicitReferenceStaticBounds::<List<String>>lists;
    Function<List<? extends Number>,List<? extends Number>> badWildcardCount = /*@badWildcardCount*/ExplicitReferenceStaticBounds::<Integer,Long>lists;
    Function<? super Integer,C> badWildcardCtor = /*@badWildcardCtor*/C::<String>new;
    Function<? super Integer,C> goodWildcardCtor = C::<Integer>new;
    void f(ExplicitReferenceStaticBounds<Number> typed, ExplicitReferenceStaticBounds raw) {
        Function<String,String> badInst = /*@badInst*/typed::<String>id;
        Function<Integer,Integer> goodInst = typed::<Integer>id;
        Function<Object,Object> goodRaw = raw::<String>id;
        Function<Object,Object> goodRawCount = raw::<Integer,Long>id;
    }
}
//? diag type-mismatch badRet
//? diag type-mismatch badBound
//? diag type-mismatch badF
//? diag type-mismatch badNested
//? diag type-mismatch badInst
//? diag type-mismatch badWildcardBound
//? diag type-mismatch badWildcardCount
//? diag type-mismatch badWildcardCtor
//? diag exact
