//- /ExplicitArray.java
import java.util.List;
class ExplicitArray {
    Object illegal = new /*@arrayError*/List<String>[1];
    List<?>[] reifiable = new List<?>[1];
}
//? diag type-mismatch arrayError
//? diag only unchecked
//? diag exact
