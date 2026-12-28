//- /src/main/java/app/AppProperties.java
package app;
import org.springframework.boot.context.properties.ConfigurationProperties;
@ConfigurationProperties(prefix = "app")
class AppProperties {
    private String /*@namedef*/name;
}

//- /src/main/java/org/springframework/boot/context/properties/ConfigurationProperties.java
package org.springframework.boot.context.properties;
public @interface ConfigurationProperties {
    String value() default "";
    String prefix() default "";
}

//- /src/main/resources/META-INF/spring-configuration-metadata.json
{
  "groups": [
    {"name": "server", "type": "org.example.boot.ServerProperties"},
    {"name": "server.servlet", "type": "org.example.boot.ServerProperties.Servlet"}
  ],
  "properties": [
    {"name": "server.port", "type": "java.lang.Integer", "defaultValue": 8080},
    {"name": "server.servlet.context-path", "type": "java.lang.String"},
    {"name": "server.servlet.path", "type": "java.lang.String",
     "deprecation": {"level": "error", "replacement": "spring.mvc.servlet.path"}}
  ]
}

//- /src/main/resources/application.yml
server: {po/*@port*/rt: 8080, servlet: {context-path: "/api #v, x", pa/*@dep*/th: /old}, typo-/*@unknown*/port: 9}
app: {na/*@nav*/me: 'x'}

//? hover port ~ "Integer server.port = 8080"
//? def nav -> namedef
//? diag deprecated-config-property dep
//? diag unknown-config-property unknown
//? diag only unknown-config-property
