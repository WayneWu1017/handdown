//! `handdown models`: the tested records for this computer's GPU, public and local side by side.
//!
//! The public database (`data/models/database.json`) and the model aliases
//! (`data/models/aliases.json`) are embedded with `include_str!`, so the command never reads
//! the network or the repository. The local half is built from the same records the export
//! uses ([`super::export`]), merged by model (after alias), task type and size. Both renderers
//! print English only and never fail on missing data: an unknown GPU lists every GPU (or says
//! there is nothing), and local records without a GPU are counted in a last line.

use std::collections::BTreeMap;

use serde::Deserialize;

use crate::stats::{Export, Group};

/// The public database, embedded at build time.
const DATABASE_JSON: &str = include_str!("../../data/models/database.json");
/// Model code to database name; the keys are lowercase.
const ALIASES_JSON: &str = include_str!("../../data/models/aliases.json");

/// The `handdown config` hint shown when this computer's GPU is unknown.
const CONFIG_HINT: &str = "handdown config --gpu ... --vram-gb ...";

/// What `handdown models` shows.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct ModelsOptions {
    /// List every GPU instead of only this computer's.
    pub all: bool,
    /// Split every task type into one entry per size.
    pub by_size: bool,
}

/// The embedded public database, as built by `scripts/aggregate_models.py`.
#[derive(Debug, Deserialize)]
struct Database {
    results: Vec<PublicResult>,
    setups: Vec<PublicSetup>,
}

/// One public cell: (gpu, vram_gb, model, task_type, size).
#[derive(Debug, Deserialize)]
struct PublicResult {
    gpu: Option<String>,
    vram_gb: Option<u32>,
    model: String,
    task_type: String,
    size: String,
    /// Tasks excluding the cancelled ones.
    tasks: usize,
    delivery: DeliveryCounts,
    delegate_again: DelegateAgainCounts,
}

/// One public setup: a model run with one server/RAM/reasoning/context combination.
#[derive(Debug, Deserialize)]
struct PublicSetup {
    gpu: Option<String>,
    vram_gb: Option<u32>,
    ram_gb: Option<u32>,
    server: String,
    model: String,
    reasoning: Option<String>,
    context_window: Option<u64>,
    submissions: usize,
    tasks: usize,
    secs: Option<Secs>,
}

#[derive(Debug, Deserialize)]
struct Secs {
    min: Option<u64>,
    max: Option<u64>,
}

/// Delivery counts. Every key is always present in the embedded database.
#[derive(Debug, Default, Deserialize, PartialEq, Eq)]
struct DeliveryCounts {
    independent: usize,
    assisted: usize,
    partial: usize,
    failed: usize,
    unconfirmed: usize,
}

impl DeliveryCounts {
    fn rated(&self) -> usize {
        self.independent + self.assisted + self.partial + self.failed
    }

    fn delivered(&self) -> usize {
        self.independent + self.assisted
    }
}

#[derive(Debug, Default, Deserialize, PartialEq, Eq)]
struct DelegateAgainCounts {
    yes: usize,
    split: usize,
    no: usize,
    unreported: usize,
}

/// The counts of one cell: public (the embedded database) and local (this computer).
#[derive(Debug, Default, PartialEq, Eq)]
struct Cell {
    /// Public tasks (cancelled ones already excluded).
    public_tasks: usize,
    public: DeliveryCounts,
    public_again: DelegateAgainCounts,
    /// Local tasks; zero when there is no local record for the cell.
    local_tasks: usize,
    local: DeliveryCounts,
}

impl Cell {
    fn add_public(&mut self, result: &PublicResult) {
        self.public_tasks += result.tasks;
        self.public.independent += result.delivery.independent;
        self.public.assisted += result.delivery.assisted;
        self.public.partial += result.delivery.partial;
        self.public.failed += result.delivery.failed;
        self.public.unconfirmed += result.delivery.unconfirmed;
        self.public_again.yes += result.delegate_again.yes;
        self.public_again.split += result.delegate_again.split;
        self.public_again.no += result.delegate_again.no;
        self.public_again.unreported += result.delegate_again.unreported;
    }

    fn add_local(&mut self, counts: &LocalCounts) {
        self.local_tasks += counts.tasks;
        self.local.independent += counts.independent;
        self.local.assisted += counts.assisted;
        self.local.partial += counts.partial;
        self.local.failed += counts.failed;
        self.local.unconfirmed += counts.unconfirmed;
    }

    fn merge(&mut self, other: &Cell) {
        self.public_tasks += other.public_tasks;
        self.local_tasks += other.local_tasks;
        self.public = DeliveryCounts {
            independent: self.public.independent + other.public.independent,
            assisted: self.public.assisted + other.public.assisted,
            partial: self.public.partial + other.public.partial,
            failed: self.public.failed + other.public.failed,
            unconfirmed: self.public.unconfirmed + other.public.unconfirmed,
        };
        self.public_again.yes += other.public_again.yes;
        self.public_again.split += other.public_again.split;
        self.public_again.no += other.public_again.no;
        self.public_again.unreported += other.public_again.unreported;
        self.local = DeliveryCounts {
            independent: self.local.independent + other.local.independent,
            assisted: self.local.assisted + other.local.assisted,
            partial: self.local.partial + other.local.partial,
            failed: self.local.failed + other.local.failed,
            unconfirmed: self.local.unconfirmed + other.local.unconfirmed,
        };
    }
}

/// The merged local counts of one (model after alias, task_type, size) cell.
#[derive(Debug, Default)]
struct LocalCounts {
    tasks: usize,
    independent: usize,
    assisted: usize,
    partial: usize,
    failed: usize,
    unconfirmed: usize,
}

/// The alias name of a model, or the name itself when it has no entry. Alias keys are
/// lowercase; an unknown name is left as it is.
fn alias(name: &str) -> String {
    let aliases: BTreeMap<String, String> = serde_json::from_str(ALIASES_JSON).unwrap_or_default();
    aliases
        .get(&name.to_lowercase())
        .cloned()
        .unwrap_or_else(|| name.to_string())
}

/// Whether a record's GPU matches: same name and same `vram_gb`. A record with no GPU never
/// matches, even when this computer's GPU is unknown.
fn matches_gpu(
    record_gpu: Option<&str>,
    record_vram: Option<u32>,
    gpu: Option<&str>,
    vram_gb: Option<u32>,
) -> bool {
    match (record_gpu, gpu) {
        (Some(record), Some(wanted)) => record == wanted && record_vram == vram_gb,
        _ => false,
    }
}

/// The tasks of a group, leaving out the cancelled ones as the public database does.
fn tasks_without_cancelled(group: &Group) -> usize {
    let cancelled = group.verify.failures.get("cancelled").copied().unwrap_or(0);
    group.tasks.saturating_sub(cancelled)
}

/// Merge the export groups of one GPU into (model after alias, task_type, size) cells.
fn merge_locals(
    export: &Export,
    gpu: Option<&str>,
    vram_gb: Option<u32>,
) -> BTreeMap<(String, String, String), LocalCounts> {
    let mut cells: BTreeMap<(String, String, String), LocalCounts> = BTreeMap::new();
    for group in &export.groups {
        if !matches_gpu(group.gpu.as_deref(), group.vram_gb, gpu, vram_gb) {
            continue;
        }
        let cell = cells
            .entry((
                alias(&group.model),
                group.task_type.clone(),
                group.size.clone(),
            ))
            .or_default();
        cell.tasks += tasks_without_cancelled(group);
        cell.independent += group.delivery.independent;
        cell.assisted += group.delivery.assisted;
        cell.partial += group.delivery.partial;
        cell.failed += group.delivery.failed;
        cell.unconfirmed += group.delivery.unconfirmed;
    }
    cells
}

/// The models of one GPU with any public record, in the database's order.
fn models_of_gpu(database: &Database, gpu: Option<&str>, vram_gb: Option<u32>) -> Vec<String> {
    let mut models: Vec<String> = Vec::new();
    for result in &database.results {
        if matches_gpu(result.gpu.as_deref(), result.vram_gb, gpu, vram_gb) {
            let model = alias(&result.model);
            if !models.contains(&model) {
                models.push(model);
            }
        }
    }
    models
}

/// The (gpu, vram_gb) pairs the public database holds, in the database's order.
fn public_gpus(database: &Database) -> Vec<(Option<String>, Option<u32>)> {
    let mut gpus: Vec<(Option<String>, Option<u32>)> = Vec::new();
    let mut push = |gpu: Option<String>, vram_gb: Option<u32>| {
        if !gpus.contains(&(gpu.clone(), vram_gb)) {
            gpus.push((gpu, vram_gb));
        }
    };
    for result in &database.results {
        push(result.gpu.clone(), result.vram_gb);
    }
    for setup in &database.setups {
        push(setup.gpu.clone(), setup.vram_gb);
    }
    gpus
}

/// The header line of one GPU block.
fn gpu_label(gpu_name: Option<&str>, vram_gb: Option<u32>) -> String {
    match (gpu_name, vram_gb) {
        (Some(name), Some(vram)) => format!("{name} {vram} GB"),
        (Some(name), None) => name.to_string(),
        (None, Some(vram)) => format!("(GPU with {vram} GB)"),
        (None, None) => "(GPU unknown)".to_string(),
    }
}

/// Render `handdown models`. `local` is the grouped export of this computer's records;
/// `gpu` and `vram_gb` are this computer's GPU, as [`crate::hardware::resolve`] returned it.
pub fn render_models(
    local: &Export,
    gpu: Option<&str>,
    vram_gb: Option<u32>,
    opts: ModelsOptions,
) -> String {
    let database: Database = match serde_json::from_str(DATABASE_JSON) {
        Ok(database) => database,
        Err(_) => return "The embedded model database could not be read.\n".to_string(),
    };
    // Local records without a GPU are never listed; they are counted for the last line.
    let no_gpu = local
        .groups
        .iter()
        .filter(|group| group.gpu.is_none())
        .map(tasks_without_cancelled)
        .sum::<usize>();
    let mut out = String::new();
    if opts.all {
        for (gpu_name, gpu_vram) in public_gpus(&database) {
            render_gpu_block(
                &mut out,
                &database,
                local,
                gpu_name.as_deref(),
                gpu_vram,
                &opts,
            );
        }
    } else if let Some(gpu_name) = gpu {
        render_gpu_block(&mut out, &database, local, Some(gpu_name), vram_gb, &opts);
    } else {
        out.push_str(&format!(
            "GPU unknown; every GPU in the database is listed. Set it with {CONFIG_HINT}.\n\n"
        ));
        for (gpu_name, gpu_vram) in public_gpus(&database) {
            render_gpu_block(
                &mut out,
                &database,
                local,
                gpu_name.as_deref(),
                gpu_vram,
                &opts,
            );
        }
    }
    if no_gpu > 0 {
        out.push_str(&format!("{no_gpu} local tasks skipped: no GPU recorded.\n"));
    }
    out
}

/// One GPU's block, or the "no records" line when the GPU has nothing.
fn render_gpu_block(
    out: &mut String,
    database: &Database,
    local: &Export,
    gpu_name: Option<&str>,
    vram_gb: Option<u32>,
    opts: &ModelsOptions,
) {
    let models = models_of_gpu(database, gpu_name, vram_gb);
    let has_local = local
        .groups
        .iter()
        .any(|group| matches_gpu(group.gpu.as_deref(), group.vram_gb, gpu_name, vram_gb));
    if models.is_empty() && !has_local {
        out.push_str(&format!(
            "No records for {}. Use --all to see other GPUs.\n\n",
            gpu_label(gpu_name, vram_gb)
        ));
        return;
    }
    out.push_str(&gpu_label(gpu_name, vram_gb));
    out.push_str("\n\n");
    let locals = merge_locals(local, gpu_name, vram_gb);
    // A local model with no public record still gets a block of its own.
    let mut models = models;
    for (local_model, _, _) in locals.keys() {
        if !models.contains(local_model) {
            models.push(local_model.clone());
        }
    }
    for model in models {
        out.push_str(&model);
        out.push('\n');
        render_model(out, database, &locals, &model, gpu_name, vram_gb, opts);
    }
    out.push('\n');
}

/// One model's entries and setups under its name.
#[allow(clippy::too_many_arguments)]
fn render_model(
    out: &mut String,
    database: &Database,
    locals: &BTreeMap<(String, String, String), LocalCounts>,
    model: &str,
    gpu_name: Option<&str>,
    vram_gb: Option<u32>,
    opts: &ModelsOptions,
) {
    // task_type -> size -> cell, from the public results and the local cells.
    let mut by_type: BTreeMap<String, BTreeMap<String, Cell>> = BTreeMap::new();
    for result in &database.results {
        if !matches_gpu(result.gpu.as_deref(), result.vram_gb, gpu_name, vram_gb)
            || alias(&result.model) != model
        {
            continue;
        }
        let cell = by_type
            .entry(result.task_type.clone())
            .or_default()
            .entry(result.size.clone())
            .or_default();
        cell.add_public(result);
    }
    for ((local_model, task_type, size), counts) in locals {
        if local_model != model {
            continue;
        }
        let cell = by_type
            .entry(task_type.clone())
            .or_default()
            .entry(size.clone())
            .or_default();
        cell.add_local(counts);
    }
    for (task_type, sizes) in &by_type {
        out.push_str("  ");
        out.push_str(task_type);
        out.push('\n');
        if opts.by_size {
            for (size, cell) in sizes {
                out.push_str(&format!("    {size}\n"));
                render_counts(out, "    ", cell);
            }
        } else {
            let mut merged = Cell::default();
            for cell in sizes.values() {
                merged.merge(cell);
            }
            render_counts(out, "    ", &merged);
        }
    }
    // The setups are public only: the local records cannot be merged across servers.
    let setups = database
        .setups
        .iter()
        .filter(|setup| {
            matches_gpu(setup.gpu.as_deref(), setup.vram_gb, gpu_name, vram_gb)
                && alias(&setup.model) == model
        })
        .collect::<Vec<_>>();
    if !setups.is_empty() {
        out.push_str("  setups (public):\n");
        for setup in setups {
            let mut parts = vec![setup.server.clone()];
            if let Some(ram) = setup.ram_gb {
                parts.push(format!("{ram} GB RAM"));
            }
            if let Some(reasoning) = &setup.reasoning {
                parts.push(format!("reasoning {reasoning}"));
            }
            if let Some(context) = setup.context_window {
                parts.push(format!("context {context}"));
            }
            parts.push(format!("{} submissions", setup.submissions));
            parts.push(format!("{} tasks", setup.tasks));
            if let Some(secs) = &setup.secs {
                match (secs.min, secs.max) {
                    (Some(min), Some(max)) => parts.push(format!("median {min}-{max} s")),
                    (Some(min), None) => parts.push(format!("median {min} s")),
                    (None, Some(max)) => parts.push(format!("median {max} s")),
                    (None, None) => {}
                }
            }
            out.push_str(&format!("    {}\n", parts.join(", ")));
        }
    }
}

/// The `public` and (when there are local records) `local` lines of one cell.
fn render_counts(out: &mut String, indent: &str, cell: &Cell) {
    let has_public = cell.public_tasks > 0 || cell.public != DeliveryCounts::default();
    let public = if has_public {
        counts_text(cell.public_tasks, &cell.public, &cell.public_again)
    } else {
        "none".to_string()
    };
    out.push_str(&format!("{indent}public  {public}\n"));
    if cell.local_tasks > 0 {
        out.push_str(&format!(
            "{indent}local   {}\n",
            counts_text(
                cell.local_tasks,
                &cell.local,
                &DelegateAgainCounts::default()
            )
        ));
    }
}

/// One counts text, e.g. `24 tasks: delivered 96% (as-is 3, fixed by cloud 20, unused 1)`.
/// `tasks` is every task of the cell (cancelled ones already excluded); the rate is only
/// shown when independent + assisted + partial + failed is 10 or more. The tasks nobody
/// rated are named apart.
fn counts_text(tasks: usize, counts: &DeliveryCounts, again: &DelegateAgainCounts) -> String {
    let rated = counts.rated();
    let split = format!(
        "as-is {}, fixed by cloud {}, unused {}",
        counts.independent,
        counts.assisted,
        counts.partial + counts.failed
    );
    let unit = if tasks == 1 { "task" } else { "tasks" };
    let mut text = if rated >= 10 {
        format!(
            "{tasks} {unit}: delivered {}% ({split})",
            counts.delivered() * 100 / rated
        )
    } else {
        format!("{tasks} {unit}: {split} (too few for a rate)")
    };
    let not_rated = tasks.saturating_sub(rated);
    if not_rated > 0 {
        text.push_str(&format!(", {not_rated} not rated"));
    }
    if again.yes + again.split + again.no > 0 {
        text.push_str(&format!(
            ", again: yes {}, split {}, no {}",
            again.yes, again.split, again.no
        ));
    }
    text
}

/// Render the records block of `handdown_status` for one model on this computer's GPU.
/// `local` is `None` when the local records could not be read; the `local` values are then
/// left out. `gpu` and `vram_gb` are as [`crate::hardware::resolve`] returned them.
pub fn render_status(
    local: Option<&Export>,
    gpu: Option<&str>,
    vram_gb: Option<u32>,
    model: &str,
) -> String {
    let database: Database = match serde_json::from_str(DATABASE_JSON) {
        Ok(database) => database,
        Err(_) => return String::new(),
    };
    let model = alias(model);
    let Some(gpu_name) = gpu else {
        return "records: unknown GPU (see handdown models)\n".to_string();
    };
    // Sizes are merged; the task types are printed in the database's order, then local ones.
    let mut task_types: Vec<String> = Vec::new();
    for result in &database.results {
        if matches_gpu(
            result.gpu.as_deref(),
            result.vram_gb,
            Some(gpu_name),
            vram_gb,
        ) && alias(&result.model) == model
            && !task_types.contains(&result.task_type)
        {
            task_types.push(result.task_type.clone());
        }
    }
    if let Some(export) = local {
        for group in &export.groups {
            if matches_gpu(group.gpu.as_deref(), group.vram_gb, Some(gpu_name), vram_gb)
                && alias(&group.model) == model
                && !task_types.contains(&group.task_type)
            {
                task_types.push(group.task_type.clone());
            }
        }
    }
    if task_types.is_empty() {
        return format!("records for {model} on this GPU: none\n");
    }
    let width = task_types.iter().map(|t| t.len()).max().unwrap_or(4).max(4);
    let mut out = format!("records for {model} on this GPU (delivered / rated):\n");
    for task_type in &task_types {
        let mut public = DeliveryCounts::default();
        let mut has_public = false;
        for result in &database.results {
            if matches_gpu(
                result.gpu.as_deref(),
                result.vram_gb,
                Some(gpu_name),
                vram_gb,
            ) && alias(&result.model) == model
                && result.task_type == *task_type
            {
                has_public = true;
                public.independent += result.delivery.independent;
                public.assisted += result.delivery.assisted;
                public.partial += result.delivery.partial;
                public.failed += result.delivery.failed;
                public.unconfirmed += result.delivery.unconfirmed;
            }
        }
        let mut local_counts = DeliveryCounts::default();
        let mut has_local = false;
        if let Some(export) = local {
            for group in &export.groups {
                if matches_gpu(group.gpu.as_deref(), group.vram_gb, Some(gpu_name), vram_gb)
                    && alias(&group.model) == model
                    && group.task_type == *task_type
                {
                    has_local = true;
                    local_counts.independent += group.delivery.independent;
                    local_counts.assisted += group.delivery.assisted;
                    local_counts.partial += group.delivery.partial;
                    local_counts.failed += group.delivery.failed;
                    local_counts.unconfirmed += group.delivery.unconfirmed;
                }
            }
        }
        let public_text = if has_public {
            format!("{}/{}", public.delivered(), public.rated())
        } else {
            "-".to_string()
        };
        let local_text = if has_local {
            format!("{}/{}", local_counts.delivered(), local_counts.rated())
        } else {
            "-".to_string()
        };
        out.push_str(&format!(
            "  {task_type:<width$}  public {public_text}   local {local_text}\n"
        ));
    }
    out.push_str("details: handdown models\n");
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::stats::export::{DelegateAgainCounts, DeliveryCounts};

    fn group(
        model: &str,
        task_type: &str,
        size: &str,
        gpu: Option<&str>,
        vram_gb: Option<u32>,
        delivery: [usize; 5],
    ) -> Group {
        Group {
            server: "basalt".into(),
            gpu: gpu.map(str::to_string),
            vram_gb,
            ram_gb: None,
            model: model.into(),
            reasoning: None,
            context_window: None,
            task_type: task_type.into(),
            size: size.into(),
            language: None,
            handdown_versions: vec!["0.20.0".into()],
            tasks: delivery.iter().sum(),
            continued: 0,
            verify: Default::default(),
            delivery: DeliveryCounts {
                independent: delivery[0],
                assisted: delivery[1],
                partial: delivery[2],
                failed: delivery[3],
                unconfirmed: delivery[4],
            },
            shortfall_cause: Default::default(),
            delegate_again: DelegateAgainCounts::default(),
            median: Default::default(),
        }
    }

    fn export(groups: Vec<Group>) -> Export {
        Export {
            format: 2,
            note: String::new(),
            groups,
            skipped: 0,
        }
    }

    const GPU: &str = "NVIDIA GeForce RTX 5060 Ti";
    const VRAM: u32 = 16;

    #[test]
    fn as_is_and_fixed_by_cloud_are_counted_apart() {
        let local = export(vec![group(
            "Some-Model",
            "cross_file",
            "medium",
            Some(GPU),
            Some(VRAM),
            [3, 8, 1, 0, 0],
        )]);
        let text = render_models(&local, Some(GPU), Some(VRAM), ModelsOptions::default());
        assert!(
            text.contains("public  none\n    local   12 tasks: delivered 91% (as-is 3, fixed by cloud 8, unused 1)\n"),
            "{text}"
        );
    }

    #[test]
    fn cancelled_local_tasks_and_skipped_tasks_are_counted_by_task() {
        let mut with_cancelled = group(
            "Some-Model",
            "cross_file",
            "medium",
            Some(GPU),
            Some(VRAM),
            [1, 0, 0, 0, 2],
        );
        with_cancelled.verify.failures.insert("cancelled".into(), 1);
        let no_gpu = group("Some-Model", "ui", "medium", None, None, [3, 0, 0, 0, 0]);
        let local = export(vec![with_cancelled, no_gpu]);
        let text = render_models(&local, Some(GPU), Some(VRAM), ModelsOptions::default());
        assert!(
            text.contains("local   2 tasks: as-is 1, fixed by cloud 0, unused 0 (too few for a rate), 1 not rated\n"),
            "{text}"
        );
        assert!(
            text.ends_with("3 local tasks skipped: no GPU recorded.\n"),
            "{text}"
        );
    }

    #[test]
    fn percent_needs_ten_rated() {
        let local = export(vec![group(
            "Qwen4-35B-A3B-NVFP4",
            "cross_file",
            "medium",
            Some(GPU),
            Some(VRAM),
            [9, 0, 0, 0, 0],
        )]);
        let text = render_models(&local, Some(GPU), Some(VRAM), ModelsOptions::default());
        // 9 rated of 9: below the ten needed for a rate.
        assert!(
            text.contains("9 tasks: as-is 9, fixed by cloud 0, unused 0 (too few for a rate)"),
            "{text}"
        );
        let local = export(vec![group(
            "Qwen4-35B-A3B-NVFP4",
            "cross_file",
            "medium",
            Some(GPU),
            Some(VRAM),
            [5, 5, 0, 0, 0],
        )]);
        let text = render_models(&local, Some(GPU), Some(VRAM), ModelsOptions::default());
        assert!(
            text.contains("10 tasks: delivered 100% (as-is 5, fixed by cloud 5, unused 0)"),
            "{text}"
        );
    }

    #[test]
    fn unrated_tasks_are_shown_apart() {
        // A local cell with only unconfirmed tasks shows the count apart, never a rate.
        let local = export(vec![group(
            "Some-Model",
            "zz_custom_type",
            "medium",
            Some(GPU),
            Some(VRAM),
            [0, 0, 0, 0, 4],
        )]);
        let text = render_models(&local, Some(GPU), Some(VRAM), ModelsOptions::default());
        assert!(
            text.contains(
                "4 tasks: as-is 0, fixed by cloud 0, unused 0 (too few for a rate), 4 not rated"
            ),
            "{text}"
        );
    }

    #[test]
    fn alias_names_merge() {
        // The configured model may be an alias code; the database name matches it.
        let text = render_status(None, Some(GPU), Some(VRAM), "qwen4-nvfp4");
        assert!(
            text.starts_with("records for Qwen4-35B-A3B-NVFP4 on this GPU"),
            "{text}"
        );
        // A local record named by its code merges with the public name.
        let local = export(vec![group(
            "qwen4-nvfp4",
            "ui",
            "medium",
            Some(GPU),
            Some(VRAM),
            [1, 0, 0, 0, 0],
        )]);
        let text = render_models(&local, Some(GPU), Some(VRAM), ModelsOptions::default());
        assert!(text.contains("Qwen4-35B-A3B-NVFP4\n"), "{text}");
        assert!(!text.contains("qwen4-nvfp4"), "{text}");
    }

    #[test]
    fn other_gpus_are_hidden_without_all() {
        let local = export(vec![group(
            "Muse-Glimmer-1.5-30B-NVFP4",
            "cross_file",
            "medium",
            Some("NVIDIA GeForce RTX 5090"),
            Some(32),
            [1, 0, 0, 0, 0],
        )]);
        let text = render_models(&local, Some(GPU), Some(VRAM), ModelsOptions::default());
        assert!(!text.contains("5090"), "{text}");
        assert!(text.contains(GPU), "{text}");
        // The same name with different VRAM does not match either.
        let text = render_models(&local, Some(GPU), Some(32), ModelsOptions::default());
        assert!(!text.contains("Muse"), "{text}");
        // --all lists every GPU.
        let text = render_models(
            &local,
            None,
            None,
            ModelsOptions {
                all: true,
                ..Default::default()
            },
        );
        assert!(text.contains("NVIDIA GeForce RTX 5090 32 GB"), "{text}");
        assert!(text.contains(GPU), "{text}");
    }

    #[test]
    fn unknown_gpu_lists_everything() {
        let local = export(vec![]);
        let text = render_models(&local, None, None, ModelsOptions::default());
        assert!(
            text.contains("handdown config --gpu ... --vram-gb ..."),
            "{text}"
        );
        assert!(text.contains(GPU), "{text}");
        assert!(text.contains("NVIDIA GeForce RTX 5090"), "{text}");
        // A GPU with no record says so and exits normally.
        let text = render_models(
            &local,
            Some("Some Other GPU"),
            Some(8),
            ModelsOptions::default(),
        );
        assert_eq!(
            text,
            "No records for Some Other GPU 8 GB. Use --all to see other GPUs.\n\n"
        );
        // The status block says the GPU is unknown.
        assert_eq!(
            render_status(None, None, None, "qwen4-nvfp4"),
            "records: unknown GPU (see handdown models)\n"
        );
    }

    #[test]
    fn by_size_splits_rows() {
        let local = export(vec![
            group(
                "Some-Model",
                "cross_file",
                "small",
                Some(GPU),
                Some(VRAM),
                [1, 0, 0, 0, 0],
            ),
            group(
                "Some-Model",
                "cross_file",
                "large",
                Some(GPU),
                Some(VRAM),
                [2, 0, 0, 0, 0],
            ),
        ]);
        let merged = render_models(&local, Some(GPU), Some(VRAM), ModelsOptions::default());
        assert!(merged.contains("\n  cross_file\n    public"), "{merged}");
        let split = render_models(
            &local,
            Some(GPU),
            Some(VRAM),
            ModelsOptions {
                by_size: true,
                ..Default::default()
            },
        );
        assert!(
            split.contains("  cross_file\n    large\n    public"),
            "{split}"
        );
        assert!(split.contains("    small\n    public"), "{split}");
    }

    #[test]
    fn local_records_without_gpu_are_counted_as_skipped() {
        let local = export(vec![
            group(
                "Some-Model",
                "cross_file",
                "medium",
                None,
                None,
                [1, 0, 0, 0, 0],
            ),
            group(
                "Some-Model",
                "cross_file",
                "medium",
                Some(GPU),
                Some(VRAM),
                [1, 0, 0, 0, 0],
            ),
        ]);
        let text = render_models(&local, Some(GPU), Some(VRAM), ModelsOptions::default());
        assert!(
            text.ends_with("1 local tasks skipped: no GPU recorded.\n"),
            "{text}"
        );
    }

    #[test]
    fn embedded_database_parses() {
        let database: Database = serde_json::from_str(DATABASE_JSON).expect("database.json parses");
        assert!(!database.results.is_empty());
        assert!(!database.setups.is_empty());
        let aliases: BTreeMap<String, String> =
            serde_json::from_str(ALIASES_JSON).expect("aliases.json parses");
        assert!(!aliases.is_empty());
        // Every alias points at a name the database uses, or at least one alias is known
        // to point at a name outside the current database (the database grows over time).
        let mut unmatched = 0;
        for name in aliases.values() {
            if !database.results.iter().any(|result| &result.model == name)
                && !database.setups.iter().any(|setup| &setup.model == name)
            {
                unmatched += 1;
            }
        }
        assert!(
            unmatched < aliases.len(),
            "no alias matches the database at all"
        );
        // The spec's example shape: a known model has records on the 5060 Ti.
        assert!(
            database
                .results
                .iter()
                .any(|result| result.model == "Qwen4-35B-A3B-NVFP4")
        );
    }

    #[test]
    fn status_block_matches_the_spec_shape() {
        let text = render_status(None, Some(GPU), Some(VRAM), "qwen4-nvfp4");
        assert!(
            text.starts_with("records for Qwen4-35B-A3B-NVFP4 on this GPU (delivered / rated):\n"),
            "{text}"
        );
        assert!(text.contains("cross_file"), "{text}");
        assert!(text.ends_with("details: handdown models\n"), "{text}");
        // A model with no record on this GPU.
        assert_eq!(
            render_status(None, Some(GPU), Some(VRAM), "no-such-model"),
            "records for no-such-model on this GPU: none\n"
        );
    }

    #[test]
    fn long_and_multibyte_names_do_not_panic() {
        // A name no alias matches, so it stays as it is.
        let local = export(vec![group(
            "模型的名稱非常非常長的一段測試文字-model",
            "zz_custom_type",
            "medium",
            Some(GPU),
            Some(VRAM),
            [1, 0, 0, 0, 0],
        )]);
        let text = render_models(&local, Some(GPU), Some(VRAM), ModelsOptions::default());
        assert!(text.contains("模型的名稱"), "{text}");
        let text = render_status(Some(&local), Some(GPU), Some(VRAM), "模型的名稱");
        assert!(text.contains("模型的名稱"), "{text}");
    }
}
