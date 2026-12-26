import java.util.*;
import java.util.function.*;

class RawMethodRefControls {
    interface Fixed extends Function<String, Integer> {}
    interface FixedNested { void set(List<String> x); }
    interface Derived<T> extends FixedNested {}
    interface Generic<F,T> { T take(F f); }
    static <T extends Function<String,Integer>> T checked(T f) { return f; }
    static <T> T mix(Supplier<T> a, T b) { return b; }
    static Fixed existing() { return String::length; }
    static void set(List<String> x) {}
    static void acceptRaw(Function f) {}
    static int f(Object x) { return 1; }
    static int f(String x) { return 2; }
    static int varargs(Object... x) { return 1; }
    static int object(Object x) { return 0; }
    Function inferred = checked(String::length);
    Function mixed = mix(() -> existing(), String::length);
    Derived inherited = RawMethodRefControls::set;
    Fixed fixed = String::length;
    Function f1 = RawMethodRefControls::f;
    Function fv = RawMethodRefControls::varargs;
    Function<?,?> wildcard = Function.identity()::apply;
    Supplier<String> ctor = String::new;
    Function<String, Integer> bounded = String::length;
    void local() {
        Function f2 = RawMethodRefControls::object;
        acceptRaw(RawMethodRefControls::object);
        Function cast = (Function) Object::toString;
    }
}
//? diag exact
