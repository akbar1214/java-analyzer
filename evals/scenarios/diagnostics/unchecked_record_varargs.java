import java.util.List;
/*@implicit*/record Implicit<T>(T... values) {}
/*@implicit_list*/record ImplicitList(List<String>... values) {}
record Compact<T>(T... values) { /*@compact*/Compact {} }
record CompactList(List<String>... values) { /*@compact_list*/CompactList {} }
record Explicit<T>(T... values) { Explicit(T... /*@explicit*/values) { this.values=values; } }
record ExplicitList(List<String>... values) { ExplicitList(List<String>... /*@explicit_list*/values) { this.values=values; } }
record SafeCompact<T>(T... values) { @SafeVarargs SafeCompact {} }
record SafeExplicit<T>(T... values) { @SafeVarargs SafeExplicit(T... values) { this.values=values; } }
@SuppressWarnings("unchecked") record Suppressed<T>(T... values) {}
record ScopedSuppressed<T>(T... values) { @SuppressWarnings("unchecked") ScopedSuppressed {} }
record Reifiable(List<?>... values) {}
record Primitive(int... values) {}
record Raw(List... values) {}
/*@array*/record ArrayType(List<String>[]... values) {}
/*@bound*/record Bound(List<? extends Number>... values) {}
/*@overload*/record NonCanonical<T>(T... values) { @SafeVarargs NonCanonical(int ignored, T... values) { this(values); } }
/*@overload_suppress*/record NonCanonicalSuppress<T>(T... values) { @SuppressWarnings("unchecked") NonCanonicalSuppress(int ignored, T... values) { this(values); } }

//? diag unchecked implicit
//? diag unchecked implicit_list
//? diag unchecked compact
//? diag unchecked compact_list
//? diag unchecked explicit
//? diag unchecked explicit_list
//? diag unchecked array
//? diag unchecked bound
//? diag unchecked overload
//? diag unchecked overload_suppress
//? diag only unchecked
//? diag none
