//- /Calls.java
import java.util.List;
@SuppressWarnings("rawtypes")
class Calls<T> {
    @SuppressWarnings("unchecked") static void collect(List<String>... items) {}
    @SuppressWarnings("unchecked") static <E> void spread(E... items) {}
    @SuppressWarnings("unchecked") static void wild(List<? extends Number>... items) {}
    static void reifiable(List<?>... items) {}
    static void primitive(int... items) {}
    @SuppressWarnings("unchecked") static void overloaded(List<String>... items) {}
    static void overloaded(List<String> item) {}
    @SafeVarargs static <E> void safe(E... items) {}
    @SafeVarargs static void safeList(List<String>... items) {}
    @SuppressWarnings("unchecked") void member(T... items) {}
    @SuppressWarnings("unchecked") Calls(T... items) {}
    @SuppressWarnings("unchecked") static <E> E any() { return null; }
    @SuppressWarnings("unchecked") static List<String>[] array() { return null; }
    static List<String> single() { return null; }
    @SuppressWarnings("unchecked") static class Concrete {
        Concrete(List<String>... items) {}
    }
    static class GenericCtor {
        @SuppressWarnings("unchecked") <E> GenericCtor(E... items) {}
    }
    static class SafeCtor {
        @SafeVarargs SafeCtor(List<String>... items) {}
    }
    static class Shadow {
        @interface SafeVarargs {}
        @SafeVarargs @SuppressWarnings("unchecked") static void unsafe(List<String>... items) {}
    }
    void calls(List<String> one, List<String> two, List<String>[] array, List<Integer> ints, Calls<List<String>> box, Calls<String> strings) {
        /*@array0*/collect();
        /*@array1*/collect(one);
        /*@array2*/collect(one, two);
        /*@array3*/collect((List<String>) null);
        collect(array);
        collect(array());
        collect((List<String>[]) null);
        collect(null);
        collect(any());
        /*@array4*/collect(single());
        /*@array5*/collect(List.of("x"));
        /*@array6*/wild(ints);
        reifiable(one);
        reifiable();
        primitive(1, 2);
        overloaded(one);
        /*@array7*/overloaded(one, two);
        /*@array8*/overloaded();
        Calls.<List<String>>/*@array9*/spread(one);
        Calls.<List<String>>/*@array10*/spread();
        Calls.<List<String>>spread(array);
        Calls.<List<?>>spread(one);
        spread("x");
        spread();
        safe(one);
        safeList(one);
        java.util.Arrays.asList(one);
        box./*@array11*/member(one);
        box./*@array12*/member();
        strings.member("s");
        new /*@array13*/Calls<List<String>>(one);
        new Calls<List<String>>(array);
        new Calls<String>("s");
        new /*@array14*/Concrete(one);
        new /*@array15*/Concrete();
        new Concrete(array);
        new SafeCtor(one);
        new <List<String>> /*@array16*/GenericCtor(one);
        new <List<?>> GenericCtor(one);
        Shadow./*@array17*/unsafe(one);
    }
    @SuppressWarnings("unchecked") void suppressed(List<String> one) { collect(one); }
    <X> void typeVariable(X x) { Calls.<X>/*@array18*/spread(x); }
    @SafeVarargs static <E> void safeCaller(E... items) { Calls.<E>/*@array19*/spread(items[0]); }
    static <E> @SuppressWarnings("unchecked") void late(E item) { Calls.<E>spread(item); }
    @SuppressWarnings("un"+"checked") static <E> void folded(E item) { Calls.<E>spread(item); }
}
//? diag unchecked array0
//? diag unchecked array1
//? diag unchecked array2
//? diag unchecked array3
//? diag unchecked array4
//? diag unchecked array5
//? diag unchecked array6
//? diag unchecked array7
//? diag unchecked array8
//? diag unchecked array9
//? diag unchecked array10
//? diag unchecked array11
//? diag unchecked array12
//? diag unchecked array13
//? diag unchecked array14
//? diag unchecked array15
//? diag unchecked array16
//? diag unchecked array17
//? diag unchecked array18
//? diag unchecked array19
//? diag only unchecked
//? diag none
