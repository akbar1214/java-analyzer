//? level 21
class LambdaMissing {
    final int f;
    LambdaMissing() {
        Object a = new Object() { Runnable r = () -> System.out.println(/*@lambda*/f); };
    /*@lambda_end*/}
}
class ConditionalMissing {
    final int f;
    ConditionalMissing(boolean b) {
        Object a = new Object() { { if (b) System.out.println(/*@conditional*/f); } };
    /*@conditional_end*/}
}
class StaticContextOnly {
    final int f;
    StaticContextOnly() { Object a = new Object() { static Object x = new Object() { int y = /*@static_context*/f; }; }; f = 1; }
}
//? diag uninitialized-variable lambda
//? diag uninitialized-final-field lambda_end
//? diag uninitialized-variable conditional
//? diag uninitialized-final-field conditional_end
//? diag static-context static_context
//? diag exact
