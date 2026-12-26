import java.lang.annotation.*;
class Main {
    @Target(ElementType.TYPE_USE) @Retention(RetentionPolicy.RUNTIME) @interface A {}
    @Target(ElementType.TYPE_USE) @Retention(RetentionPolicy.RUNTIME) @interface B {}
    int value @A /*@a*/[];
    int @B [] matrix/*@b*/[];
    int method() @A /*@c*/[] { return null; }
    void f(int x @B /*@d*/[], int y/*@e*/[]) {
        int local/*@f*/[/* keep */] = new int[1];
        int plain/*@g*/[] = new int[1];
    }
    int @A[] multi @B /*@h*/[] /* dimension */ [];
    int m, n/*@i*/[];
}
//? assist fix_redundancy a ; has "int @A [] value;"
//? assist fix_redundancy b ; has "int[] @B [] matrix;"
//? assist fix_redundancy c ; has "int @A [] method() {"
//? assist fix_redundancy d ; has "int @B [] x,"
//? assist fix_redundancy e ; has "int[] y"
//? assist fix_redundancy f ; has "int[/* keep */] local = new int[1];"
//? assist fix_redundancy g ; has "int[] plain"
//? assist fix_redundancy h ; has "int @B [] /* dimension */ [] @A[] multi;"
//? noassist fix_redundancy i
