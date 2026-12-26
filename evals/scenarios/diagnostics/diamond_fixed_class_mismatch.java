import java.util.*;
class DiamondFixedClass {
    static void number(Number n) {}
    static void text(String s) {}
    static void set(Set<String> s) {}
    static void map(Map<String,String> m) {}
    static void optional(Optional<String> o) {}
    static void primitive(int n) {}
    static void array(String[] xs) {}
    static void varargs(String... xs) {}
    static void list(List<String> xs) {}
    static void collection(Collection<Integer> xs) {}
    static class Raw<T extends Number> { void receive(T value) {} }
    String ret() { return /*@bad1*/new ArrayList<>(); }
    void f(Raw raw) {
        String s = /*@bad2*/new ArrayList<>();
        Number n = /*@bad3*/new HashSet<>();
        String[] a = /*@bad4*/new ArrayList<>();
        /*@bad5*/number(new ArrayList<>());
        /*@bad6*/text(new ArrayList< >());
        /*@bad7*/set(new ArrayList<>());
        /*@bad8*/map(new ArrayList<>());
        /*@bad9*/optional(new ArrayList<>());
        /*@bad10*/primitive(new ArrayList<>());
        /*@bad11*/array(new ArrayList<>());
        /*@bad12*/varargs((new ArrayList<>()));
        raw./*@bad13*/receive(new ArrayList<>());
        List<String> good = new ArrayList<>();
        Collection<Integer> good2 = new HashSet<>();
        list(new ArrayList<>());
        collection(new ArrayList<>());
        Object obj = new ArrayList<>();
    }
}
//? diag type-mismatch bad1
//? diag type-mismatch bad2
//? diag type-mismatch bad3
//? diag type-mismatch bad4
//? diag argument-mismatch bad5
//? diag argument-mismatch bad6
//? diag argument-mismatch bad7
//? diag argument-mismatch bad8
//? diag argument-mismatch bad9
//? diag argument-mismatch bad10
//? diag argument-mismatch bad11
//? diag argument-mismatch bad12
//? diag argument-mismatch bad13
//? diag exact
