use crate::filter::FilterParams;
use crate::pagination::LimitParam;
use crate::pagination::OffsetParam;
use crate::pagination::Pagination;
use crate::search::SearchParams;
use crate::sort::SortingParams;

#[derive(Clone, Debug, Default)]
pub struct Params {
    pub filters: Option<FilterParams>,
    pub search: Option<SearchParams>,
    pub sort_by: Option<SortingParams>,
    pub limit: Option<LimitParam>,
    pub offset: Option<OffsetParam>,
    pub pagination: Option<Pagination>,
}

impl Params {
    pub(crate) const DEFAULT_PAGE_SIZE: u32 = 20;

    pub(crate) fn page_size(&self) -> u32 {
        if let Some(limit) = &self.limit {
            return limit.0.max(1);
        }
        match &self.pagination {
            Some(Pagination::Serial(serial)) => serial.limit(),
            Some(Pagination::Slice(slice)) => slice.limit(),
            _ => Self::DEFAULT_PAGE_SIZE,
        }
    }

    /// Maximum rows to fetch, including the extra row used to detect the next page.
    pub fn fetch_limit(&self) -> Option<u64> {
        if self.pagination.is_some() {
            Some(u64::from(self.page_size()) + u64::from(self.limit_plus_one()))
        } else {
            self.limit.as_ref().map(|limit| u64::from(limit.0))
        }
    }

    /// Column names referenced by filters and search.
    pub fn filter_and_search_fields(&self) -> impl Iterator<Item = &str> {
        let filters = self
            .filters
            .iter()
            .flat_map(|group| group.filters.iter().map(|f| f.field.as_str()));
        let search = self
            .search
            .iter()
            .flat_map(|search| search.fields.iter().map(String::as_str));
        filters.chain(search)
    }

    /// Check filter and search fields against the columns an application exposes.
    /// Names match exactly, including case, qualification and identifier quotes.
    pub fn validate_allowed_fields(&self, allowed: &[&str]) -> Result<(), String> {
        if let Some(field) = self
            .filter_and_search_fields()
            .find(|field| !allowed.contains(field))
        {
            return Err(format!(
                "Field {field:?} is not in the allowed columns list"
            ));
        }
        Ok(())
    }

    /// Checks if the params have no modifications (empty state)
    pub fn is_empty(&self) -> bool {
        self.filters.is_none()
            && self.search.is_none()
            && self.sort_by.is_none()
            && self.pagination.is_none()
            && self.limit.is_none()
            && self.offset.is_none()
    }

    /// Checks if the params have any modifications (opposite of is_empty)
    pub fn has_modifications(&self) -> bool {
        !self.is_empty()
    }

    pub fn is_disable_total_count(&self) -> bool {
        match &self.pagination {
            Some(Pagination::Slice(slice)) => slice.disable_total_count,
            _ => false, // Cursor and Serial does not have disable_total_count
        }
    }

    /// Returns 1 if pagination type requires LIMIT+1 for has_next detection, 0 otherwise
    pub fn limit_plus_one(&self) -> u32 {
        match &self.pagination {
            Some(Pagination::Slice(_)) => 1,  // Slice needs +1 for has_next
            Some(Pagination::Cursor(_)) => 1, // Cursor needs +1 for has_next
            Some(Pagination::Serial(_)) => 0, // Serial doesn't need +1 (uses total count)
            None => 0,                        // No pagination, no +1
        }
    }
}

#[cfg(test)]
mod tests {
    use crate::ParamsBuilder;

    #[test]
    fn allowlist_checks_both_filter_and_search_names_exactly() {
        let params = ParamsBuilder::new()
            .filter()
            .eq("users.status", "active")
            .done()
            .search()
            .query("Jane")
            .fields(["display_name"])
            .done()
            .build();
        assert!(
            params
                .validate_allowed_fields(&["users.status", "display_name"])
                .is_ok()
        );
        assert!(
            params
                .validate_allowed_fields(&["status", "display_name"])
                .is_err()
        );
        assert!(
            params
                .validate_allowed_fields(&["users.status", "Display_Name"])
                .is_err()
        );
        assert!(params.validate_allowed_fields(&[]).is_err());
    }
}
