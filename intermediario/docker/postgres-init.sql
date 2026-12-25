-- Role de menor privilégio usada pela API em tempo de execução.
-- Migrations e DDL ficam com a role administradora (variável MIGRATE_DATABASE_URL).
CREATE ROLE biblioteca_app LOGIN PASSWORD 'biblioteca_app';

GRANT CONNECT ON DATABASE biblioteca TO biblioteca_app;
GRANT USAGE ON SCHEMA public TO biblioteca_app;

-- Tabelas e sequences criadas pelas migrations (executadas como biblioteca)
-- passam a aceitar DML da role da aplicação.
ALTER DEFAULT PRIVILEGES FOR ROLE biblioteca IN SCHEMA public
    GRANT SELECT, INSERT, UPDATE, DELETE ON TABLES TO biblioteca_app;
ALTER DEFAULT PRIVILEGES FOR ROLE biblioteca IN SCHEMA public
    GRANT USAGE, SELECT ON SEQUENCES TO biblioteca_app;
