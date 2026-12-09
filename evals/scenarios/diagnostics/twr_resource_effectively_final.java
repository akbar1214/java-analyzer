class Main {
    static class R implements AutoCloseable {
        public void close() {}
    }

    // 资源是变量引用时必须是 final 或 effectively final（JLS 14.20.3）
    void reassignedInTry() throws Exception {
        R r = new R();
        try (/*@inTry*/r) { r = new R(); }
    }

    // javac 也拒绝：整个作用域里任何重新赋值都让变量不再是 effectively final
    void reassignedAfter() throws Exception {
        R r = new R();
        try (/*@after*/r) { }
        r = new R();
    }

    void paramReassigned(R p) throws Exception {
        p = new R();
        try (/*@param*/p) { }
    }

    // 这些写法 javac 接受，不该报
    void accepted() throws Exception {
        final R f = new R();
        try (/*@final*/f) { }
        R e = new R();
        try (/*@effectively*/e) { }
        try (/*@fresh*/R d = new R()) { d.close(); }
        R copied = new R();
        try (R x = copied) { }
        copied = new R();
    }
}

//? diag not-effectively-final inTry
//? diag not-effectively-final after
//? diag not-effectively-final param
//? diag exact
