class Main {
    void f() {
        "literal"/*@a*/.toString();
        (new String("x"))/*@b*/.toString();
        for (int i=0; i<1; (new String("x"))/*@c*/.toString()) { i++; }
        new String("x")/*@d*/.toString();
        int val = (new String("x"))/*@e*/.toString().length();
    }
}
//? noassist fix_redundancy a
//? noassist fix_redundancy b
//? noassist fix_redundancy c
//? assist fix_redundancy d ; has "new String(\"x\");"
//? assist fix_redundancy e ; has "int val = (new String(\"x\")).length();"
