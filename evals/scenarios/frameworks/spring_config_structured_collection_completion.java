//- /src/main/java/app/AppProperties.java
package app;
import java.util.List;
import java.util.Map;
import org.springframework.boot.context.properties.ConfigurationProperties;
@ConfigurationProperties(prefix = "app")
public class AppProperties {
    private List<Endpoint> users;
    private Map<String, Endpoint> sites;
    private List<RecordEndpoint> records;
    private Map<String, String> labels;
    private Map<Integer, Endpoint> numbered;
    private List<? extends Endpoint> wildcards;
    private List<Endpoint> unbound;
    public void setUsers(List<Endpoint> users) { this.users = users; }
    public void setSites(Map<String, Endpoint> sites) { this.sites = sites; }
    public void setRecords(List<RecordEndpoint> records) { this.records = records; }
    public void setLabels(Map<String, String> labels) { this.labels = labels; }
    public void setNumbered(Map<Integer, Endpoint> numbered) { this.numbered = numbered; }
    public void setWildcards(List<? extends Endpoint> wildcards) { this.wildcards = wildcards; }
    public static class Endpoint {
        private String host;
        private int timeout;
        private String readOnly;
        private String hidden;
        public String getReadOnly() { return readOnly; }
        public void setHost(String host) { this.host = host; }
        public void setTimeout(int timeout) { this.timeout = timeout; }
        public void setOnly(String value) { hidden = value; }
        public static void setStaticValue(String value) {}
        public void setAmbiguous(String value) {}
        public void setAmbiguous(int value) {}
        private void setPrivateValue(String value) {}
    }
    public record RecordEndpoint(String host, int timeout) {}
}
//- /src/main/java/org/springframework/boot/context/properties/ConfigurationProperties.java
package org.springframework.boot.context.properties;
public @interface ConfigurationProperties {
    String value() default "";
    String prefix() default "";
}
//- /src/main/resources/META-INF/spring-configuration-metadata.json
{"properties": [{"name": "app.sites.us-east.explicit", "type": "java.lang.String"}]}
//- /src/main/resources/application.yml
app:
  users:
    - host: alpha
      /*@list*/
      typo: still-open
  sites:
    us-east:
      timeout: 10
      /*@map*/
      typo: still-open
  records:
    - host: gamma
      /*@record*/
  labels:
    tenant:
      /*@scalar*/
  numbered:
    123:
      /*@numbered*/
  wildcards:
    - host: delta
      /*@wildcard*/
  unbound:
    - host: zeta
      /*@unbound*/
//- /src/main/resources/application.properties
app.users[5].ti/*@propertylist*/
app.sites.us-east.ho/*@propertymap*/
app.sites[example.com].ho/*@bracketmap*/
app.sites.example.com.ho/*@dottedmap*/
app.labels.x.ho/*@scalarprop*/
app.users[5].typo=still-open
//? complete list has "timeout" "only"
//? complete list lacks "host" "read-only" "hidden" "private-value" "ambiguous" "static-value"
//? insert list timeout ~ "timeout: " plain
//? complete map has "host" "only"
//? complete map has "explicit"
//? complete map lacks "timeout" "read-only" "hidden" "ambiguous"
//? complete record has "timeout"
//? complete record lacks "host"
//? complete scalar lacks "host" "timeout"
//? complete numbered lacks "host" "timeout"
//? complete wildcard lacks "timeout"
//? complete unbound lacks "timeout"
//? complete propertylist has "app.users[5].timeout"
//? insert propertylist app.users[5].timeout ~ "app.users[5].timeout=" plain
//? complete propertymap has "app.sites.us-east.host"
//? complete bracketmap has "app.sites[example.com].host"
//? complete dottedmap lacks "app.sites.example.com.host"
//? complete scalarprop lacks "app.labels.x.host"
//? diag none
