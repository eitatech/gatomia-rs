use minijinja::Environment;
use std::collections::HashMap;

pub struct PromptEngine<'a> {
    env: Environment<'a>,
}

impl<'a> PromptEngine<'a> {
    pub fn new() -> Self {
        let mut env = Environment::new();

        env.add_template(
            "system_prompt",
            include_str!("../templates/system_prompt.jinja"),
        )
        .unwrap();
        env.add_template(
            "leaf_system_prompt",
            include_str!("../templates/leaf_system_prompt.jinja"),
        )
        .unwrap();
        env.add_template(
            "user_prompt",
            include_str!("../templates/user_prompt.jinja"),
        )
        .unwrap();
        env.add_template(
            "cluster_repo_prompt",
            include_str!("../templates/cluster_repo_prompt.jinja"),
        )
        .unwrap();
        env.add_template(
            "cluster_module_prompt",
            include_str!("../templates/cluster_module_prompt.jinja"),
        )
        .unwrap();
        env.add_template(
            "repo_overview_prompt",
            include_str!("../templates/repo_overview_prompt.jinja"),
        )
        .unwrap();
        env.add_template(
            "module_overview_prompt",
            include_str!("../templates/module_overview_prompt.jinja"),
        )
        .unwrap();

        env.add_template(
            "update_doc_prompt",
            include_str!("../templates/update_doc_prompt.jinja"),
        )
        .unwrap();
        env.add_template(
            "create_doc_prompt",
            include_str!("../templates/create_doc_prompt.jinja"),
        )
        .unwrap();

        Self { env }
    }

    pub fn render_update_doc_prompt(
        &self,
        current_content: &str,
        user_instruction: &str,
        repo_structure: &str,
        dependency_graph: &str,
        repo_context: &str,
    ) -> Result<String, String> {
        let tmpl = self
            .env
            .get_template("update_doc_prompt")
            .map_err(|e| e.to_string())?;

        let mut context = HashMap::new();
        context.insert("current_content", current_content);
        context.insert("user_instruction", user_instruction);
        context.insert("repo_structure", repo_structure);
        context.insert("dependency_graph", dependency_graph);
        context.insert("repo_context", repo_context);

        tmpl.render(context).map_err(|e| e.to_string())
    }

    pub fn render_create_doc_prompt(
        &self,
        user_instruction: &str,
        repo_structure: &str,
        dependency_graph: &str,
        repo_context: &str,
    ) -> Result<String, String> {
        let tmpl = self
            .env
            .get_template("create_doc_prompt")
            .map_err(|e| e.to_string())?;

        let mut context = HashMap::new();
        context.insert("user_instruction", user_instruction);
        context.insert("repo_structure", repo_structure);
        context.insert("dependency_graph", dependency_graph);
        context.insert("repo_context", repo_context);

        tmpl.render(context).map_err(|e| e.to_string())
    }

    pub fn render_repo_overview_prompt(
        &self,
        repo_name: &str,
        repo_structure: &str,
        author_name: &str,
        version: &str,
    ) -> Result<String, String> {
        let tmpl = self
            .env
            .get_template("repo_overview_prompt")
            .map_err(|e| e.to_string())?;

        let mut context = HashMap::new();
        context.insert("repo_name", repo_name);
        context.insert("repo_structure", repo_structure);
        context.insert("author_name", author_name);
        context.insert("version", version);

        tmpl.render(context).map_err(|e| e.to_string())
    }

    pub fn render_module_overview_prompt(
        &self,
        module_name: &str,
        repo_structure: &str,
        author_name: &str,
        version: &str,
    ) -> Result<String, String> {
        let tmpl = self
            .env
            .get_template("module_overview_prompt")
            .map_err(|e| e.to_string())?;

        let mut context = HashMap::new();
        context.insert("module_name", module_name);
        context.insert("repo_structure", repo_structure);
        context.insert("author_name", author_name);
        context.insert("version", version);

        tmpl.render(context).map_err(|e| e.to_string())
    }

    pub fn render_system_prompt(
        &self,
        module_name: &str,
        author_name: &str,
        version: &str,
        custom_instructions: Option<&str>,
    ) -> Result<String, String> {
        let tmpl = self
            .env
            .get_template("system_prompt")
            .map_err(|e| e.to_string())?;

        let mut context = HashMap::new();
        context.insert("module_name", module_name);
        context.insert("author_name", author_name);
        context.insert("version", version);
        if let Some(opts) = custom_instructions {
            context.insert("custom_instructions", opts);
        }

        tmpl.render(context).map_err(|e| e.to_string())
    }

    pub fn render_leaf_system_prompt(
        &self,
        module_name: &str,
        author_name: &str,
        version: &str,
        custom_instructions: Option<&str>,
    ) -> Result<String, String> {
        let tmpl = self
            .env
            .get_template("leaf_system_prompt")
            .map_err(|e| e.to_string())?;

        let mut context = HashMap::new();
        context.insert("module_name", module_name);
        context.insert("author_name", author_name);
        context.insert("version", version);
        if let Some(opts) = custom_instructions {
            context.insert("custom_instructions", opts);
        }

        tmpl.render(context).map_err(|e| e.to_string())
    }

    pub fn render_user_prompt(
        &self,
        module_name: &str,
        module_tree: &str,
        formatted_core_component_codes: &str,
        existing_modules: &str,
    ) -> Result<String, String> {
        let tmpl = self
            .env
            .get_template("user_prompt")
            .map_err(|e| e.to_string())?;

        let mut context = HashMap::new();
        context.insert("module_name", module_name);
        context.insert("module_tree", module_tree);
        context.insert(
            "formatted_core_component_codes",
            formatted_core_component_codes,
        );
        context.insert("existing_modules", existing_modules);

        tmpl.render(context).map_err(|e| e.to_string())
    }

    pub fn render_cluster_repo_prompt(
        &self,
        potential_core_components: &str,
    ) -> Result<String, String> {
        let tmpl = self
            .env
            .get_template("cluster_repo_prompt")
            .map_err(|e| e.to_string())?;

        let mut context = HashMap::new();
        context.insert("potential_core_components", potential_core_components);

        tmpl.render(context).map_err(|e| e.to_string())
    }

    pub fn render_cluster_module_prompt(
        &self,
        module_name: &str,
        module_tree: &str,
        potential_core_components: &str,
    ) -> Result<String, String> {
        let tmpl = self
            .env
            .get_template("cluster_module_prompt")
            .map_err(|e| e.to_string())?;

        let mut context = HashMap::new();
        context.insert("module_name", module_name);
        context.insert("module_tree", module_tree);
        context.insert("potential_core_components", potential_core_components);

        tmpl.render(context).map_err(|e| e.to_string())
    }
}
