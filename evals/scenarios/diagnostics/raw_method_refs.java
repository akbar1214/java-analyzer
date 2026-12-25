import java.util.*;
import java.util.function.*;

class RawMethodRefs {
    interface Bounded<T extends Number> { int take(T x); }
    interface Nested<T> { int take(List<T> x); }
    interface Concrete<T> { int take(String x); }
    interface Inherited<T> extends Function<String,Integer> {}
    interface RawArray<T> { T[] make(T size); }
    static int number(Number n) { return 0; }
    static int integer(Integer n) { return 0; }
    static int strings(List<String> xs) { return 0; }
    static int rawList(List xs) { return 0; }
    static int arrayList(ArrayList xs) { return 0; }
    static int object(Object o) { return 0; }
    static int longs(long n) { return 0; }
    static String[] make(Object x) { return new String[0]; }
    Function bad = /*@bad*/String::length;
    Function okay = Object::toString;
    Function<String,Integer> good = String::length;
    BiFunction badBi = /*@badBi*/String::concat;
    BiFunction okayBi = Objects::equals;
    Function badCtor = /*@badCtor*/String::new;
    Supplier okayCtor = String::new;
    IntFunction okayArray = String[]::new;
    Function badArray = /*@badArray*/String[]::new;
    Predicate badPredicate = /*@badPredicate*/String::isEmpty;
    Predicate goodPredicate = Objects::nonNull;
    Consumer badConsumer = /*@badConsumer*/String::trim;
    Consumer okayConsumer = Object::toString;
    Bounded b1 = RawMethodRefs::number;
    Bounded b2 = /*@badBound*/RawMethodRefs::integer;
    Nested n1 = RawMethodRefs::strings;
    Nested n2 = RawMethodRefs::rawList;
    Nested n3 = /*@badNested*/RawMethodRefs::arrayList;
    Concrete c1 = String::length;
    Concrete c2 = RawMethodRefs::object;
    Concrete c3 = /*@badConcrete*/RawMethodRefs::longs;
    Inherited i1 = /*@badInherited*/String::length;
    RawArray a1 = RawMethodRefs::make;
    RawArray a2 = /*@badRawArray*/String[]::new;
}
//? diag type-mismatch bad
//? diag type-mismatch badBi
//? diag type-mismatch badCtor
//? diag type-mismatch badArray
//? diag type-mismatch badPredicate
//? diag type-mismatch badConsumer
//? diag type-mismatch badBound
//? diag type-mismatch badNested
//? diag type-mismatch badConcrete
//? diag type-mismatch badInherited
//? diag type-mismatch badRawArray
//? diag exact
