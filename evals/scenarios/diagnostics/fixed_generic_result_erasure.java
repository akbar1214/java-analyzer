import java.util.*;
class FixedResultErasure {
    static void number(Number n) {}
    static void text(String s) {}
    static void list(List<String> xs) {}
    static void collection(Collection<Integer> xs) {}
    static void obj(Object o) {}
    static void array(String[] a) {}
    static void varargs(String... a) {}
    static <T> T any() { return null; }
    static <T> List<T> values() { return null; }
    static <T> Set<T> set() { return null; }
    static <T> Map<String,T> map() { return null; }
    static <T> Optional<T> opt() { return null; }
    static class Raw<T extends Number> { void m(T value) {} }
    void f(Object o, Raw raw) {
        /*@bad1*/number(List.of());
        /*@bad2*/text(Collections.emptyList());
        /*@bad3*/text(values());
        /*@bad4*/list(new Object());
        /*@bad5*/text(new Object());
        /*@bad6*/number(new Object());
        /*@bad7*/number(o);
        raw./*@bad8*/m(List.of());
        raw./*@bad12*/m(new Object());
        /*@bad9*/list(set());
        /*@bad10*/collection(map());
        /*@bad11*/text((opt()));
        /*@bad13*/array(values());
        /*@bad14*/varargs(List.of());
        array(any());
        varargs(any());
        list(List.of());
        list(values());
        list(any());
        text(any());
        number(any());
        number(1);
        collection(values());
        collection(set());
        obj(map());
        obj(opt());
        raw.m(any());
    }
}
//? diag argument-mismatch bad1
//? diag argument-mismatch bad2
//? diag argument-mismatch bad3
//? diag argument-mismatch bad4
//? diag argument-mismatch bad5
//? diag argument-mismatch bad6
//? diag argument-mismatch bad7
//? diag argument-mismatch bad8
//? diag argument-mismatch bad9
//? diag argument-mismatch bad10
//? diag argument-mismatch bad11
//? diag argument-mismatch bad12
//? diag argument-mismatch bad13
//? diag argument-mismatch bad14
//? diag exact
