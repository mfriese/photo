use crate::theme;
use eframe::egui;
pub(super) struct PlaceOptionsCache {
    revision: u64,
    count: usize,
    loading: bool,
    group: Option<String>,
    rows: Vec<photosuite_application::place_filter::CountryOption>,
}
impl PlaceOptionsCache {
    pub(super) fn label_for(
        &self,
        selection: &photosuite_application::place_filter::Selection,
    ) -> Option<&str> {
        use photosuite_application::place_filter::Selection;
        match selection {
            Selection::Country(code) => self
                .rows
                .iter()
                .find(|country| &country.code == code)
                .map(|country| country.name.as_str()),
            Selection::Region { country, code } => self
                .rows
                .iter()
                .find(|row| &row.code == country)
                .and_then(|row| row.regions.iter().find(|region| &region.code == code))
                .map(|region| region.name.as_str()),
            Selection::Place(id) => self
                .rows
                .iter()
                .flat_map(|country| {
                    country
                        .regions
                        .iter()
                        .flat_map(|region| &region.places)
                        .chain(&country.places)
                })
                .find(|place| place.id == *id)
                .map(|place| place.name.as_str()),
        }
    }
}
impl super::Suite {
    pub(super) fn library_sidebar(&mut self, ctx: &egui::Context) {
        if !self.show_library {
            return;
        }
        let previous_group = self.group.clone();
        let previous_tags = self.tag_view.filters.clone();
        let previous_places = self.place_filter.selected.clone();
        egui::SidePanel::left("library")
            .default_width(180.).min_width(120.).max_width((ctx.content_rect().width() * 0.4).clamp(120., 260.))
            .frame(theme::panel(theme::SURFACE, 8))
            .show(ctx, |ui| {
                ui.spacing_mut().item_spacing.y = 1.;
                ui.spacing_mut().interact_size.y = 20.;
                ui.spacing_mut().button_padding.y = 1.;
                ui.visuals_mut().collapsing_header_frame = true;
                let years = {
                    let _operation = self
                        .root
                        .as_deref()
                        .map(|root| crate::diagnostics::operation(root, "ui.sidebar_year_groups"));
                    let mut years = self.collection.groups().clone();
                    for (year,months) in photosuite_application::date_correction::groups(&self.date_corrections.catalog) {years.entry(year).or_default().extend(months);}
                    // Tests and a manually supplied collection may have no loading session.
                    if years.is_empty() {
                        for media in &self.items {
                            let group = media.group();
                            let year = group.split(std::path::MAIN_SEPARATOR).next().unwrap_or(group);
                            years.entry(year.into()).or_default().insert(group.into());
                        }
                    }
                    years
                };
                egui::ScrollArea::vertical()
                    .id_salt("library_years")
                    .auto_shrink([false, false])
                    .show(ui, |ui| {
                    ui.set_min_width(ui.available_width());
                    if theme::root_navigation(ui,self.group.is_none(),"Alles").clicked() {
                        self.group=None;self.tag_view.filters.clear();self.place_filter.selected.clear();
                    }
                    ui.add_space(8.);theme::sidebar_heading(ui,"Jahre");ui.add_space(8.);
                    for (year, months) in years.into_iter().rev() {
                        let response = theme::tree_header(ui,egui::Id::new((&self.root,&year)),&year,self.group.as_deref()==Some(year.as_str()),None,
                            (self.scroll_to_photo.is_some() && self.group.as_deref()==Some(year.as_str())).then_some(true), |ui| {

                                for g in months {
                                    if g == year || crate::domain::diary::audio_year(&g).is_some() {continue;}
                                    let label=g.strip_prefix(&format!("{year}/")).unwrap_or(&g);
                                    if theme::navigation(ui,self.group.as_ref()==Some(&g),month_label(label)).clicked() {
                                        self.group=Some(g);self.tag_view.filters.clear();self.place_filter.selected.clear();
                                    }
                                }
                            });
                        if response.header_response.clicked() {
                            self.collection.prioritize(&year);
                            for source_year in photosuite_application::date_correction::source_partitions(&self.date_corrections.catalog,&year) {self.collection.prioritize(&source_year);}
                            self.group = Some(year.clone());self.tag_view.filters.clear();self.place_filter.selected.clear();
                        }
                        ui.add_space(2.);
                    }
                    self.prepare_tag_filter();
                    let scope=(self.root.clone(),self.group.clone());
                    if self.place_scope.as_ref()!=Some(&scope) {
                        self.place_filter.selected.clear();
                        self.place_scope=Some(scope);
                    }
                    let tags = self.tag_view.options_cache.as_ref().map(|c| c.tags.clone()).unwrap_or_default();
                    ui.add_space(12.);
                    if theme::filter_heading(ui,"Tags",!self.tag_view.filters.is_empty()) {self.tag_view.filters.clear();}
                    ui.add_space(8.);
                    let all_tags: Vec<_> = self.organization.catalog().map(|c| c.tags().keys().cloned().collect()).unwrap_or_default();
                    for tag in all_tags {
                        let available = tags.contains(&tag);
                        let selected = self.tag_view.filters.contains(&tag);
                        if ui.add_enabled_ui(available, |ui| theme::tag_navigation(ui, selected, &tag)).inner.on_hover_text(format!("{tag}\nNur Medien mit allen ausgewählten Tags anzeigen.")).clicked()
                            && !self.tag_view.filters.remove(&tag) {
                            self.tag_view.filters.insert(tag);
                        }
                    }
                    ui.add_space(12.);
                    ui.push_id("location_facets", |ui| {
                        if theme::filter_heading(ui,"Orte",!self.place_filter.selected.is_empty()) {self.place_filter.selected.clear();}
                        ui.add_space(8.);
                        let loading = self.collection.is_loading();
                        if self.place_options.as_ref().is_none_or(|cache| {
                            cache.revision != self.place_filter.revision()
                                || cache.group != self.group
                                || cache.loading != loading
                                || (cache.count != self.items.len()
                                    && (!loading
                                        || cache.count / super::INVENTORY_FACET_REFRESH_INTERVAL
                                            != self.items.len() / super::INVENTORY_FACET_REFRESH_INTERVAL))
                        }) {
                            let _operation = self
                                .root
                                .as_deref()
                                .map(|root| crate::diagnostics::operation(root, "ui.place_options_rebuild"));
                            if let Some(root) = self.root.as_deref() {
                                crate::diagnostics::ui_checkpoint(root, "ui.place_options.rebuild");
                            }
                            let candidates=photosuite_application::application::visible_unsorted(&self.items,"",self.group.as_deref(),false);
                            let rows=self.root.as_ref().map(|root|self.place_filter.catalog().options_in_scope(&self.items,root,&candidates)).unwrap_or_default();
                            self.place_options=Some(PlaceOptionsCache {revision:self.place_filter.revision(),count:self.items.len(),loading,group:self.group.clone(),rows});
                            if let Some(root) = self.root.as_deref() {
                                crate::diagnostics::ui_checkpoint(root, "ui.place_options.publish");
                            }
                        }
                        let options=self.place_options.as_ref().map(|cache|cache.rows.as_slice()).unwrap_or(&[]);
                        if options.is_empty() {
                            ui.label(egui::RichText::new("Noch keine Orte ermittelt").small().color(theme::MUTED))
                                .on_hover_text("Die Hintergrundprüfung ergänzt Orte aus den vorbereiteten Offline-Geodaten. Unter Settings → Geodaten vorbereiten.");
                        }
                        super::place_tree::show(ui,self.root.as_deref(),options,&mut self.place_filter.selected);
                        if !self.place_filter.error().is_empty() {ui.colored_label(theme::DANGER,self.place_filter.error());}
                    });
                    if self.root.is_none() {
                        ui.label(egui::RichText::new("Deine Ordnerstruktur erscheint hier, sobald du eine Sammlung öffnest.").small().color(theme::MUTED));
                    }
                });
            });
        if self.group != previous_group
            || self.tag_view.filters != previous_tags
            || self.place_filter.selected != previous_places
        {
            self.selected = None;
            self.gallery.selection.clear();
            self.highlighted_photo = None;
            self.scroll_to_photo = None;
            self.storyboard.clear();
            if self.group != previous_group {
                self.diary_catalog.cancel();
                self.audio_preparation.cancel();
            }
        }
    }
}
pub(super) fn month_label(value: &str) -> &str {
    match value {
        "scans" => "Scans",
        "01" | "1" => "Januar",
        "02" | "2" => "Februar",
        "03" | "3" => "März",
        "04" | "4" => "April",
        "05" | "5" => "Mai",
        "06" | "6" => "Juni",
        "07" | "7" => "Juli",
        "08" | "8" => "August",
        "09" | "9" => "September",
        "10" => "Oktober",
        "11" => "November",
        "12" => "Dezember",
        _ => value,
    }
}
