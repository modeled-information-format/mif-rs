//! An index is searched only with the model it was built with.

#[cfg(test)]
mod model {
    use mif_problem::ToProblem;
    use mif_retrieval_core::IndexMeta;
    use mif_retrieval_store::{Index, StoreError};

    #[test]
    fn another_model_revision_or_size_is_refused() {
        let path = std::path::Path::new(env!("CARGO_TARGET_TMPDIR")).join("model.db");
        for suffix in ["", "-wal", "-shm"] {
            let _ = std::fs::remove_file(format!("{}{suffix}", path.display()));
        }
        let mut index = Index::open(&path).unwrap();
        // Nothing recorded is no match either.
        assert!(index.check_embedder("a/model", "1", 3).is_err());
        let writer = index.writer().unwrap();
        writer
            .put_index_meta(&IndexMeta {
                embedder: Some("a/model".to_string()),
                embedder_revision: Some("1".to_string()),
                dims: Some(3),
                ..IndexMeta::default()
            })
            .unwrap();
        writer.commit().unwrap();
        index.check_embedder("a/model", "1", 3).unwrap();
        for (model, revision, dims) in [
            ("b/model", "1", 3),
            ("a/model", "2", 3),
            ("a/model", "1", 4),
        ] {
            let error = index.check_embedder(model, revision, dims).unwrap_err();
            assert!(matches!(error, StoreError::ModelMismatch { .. }));
            assert!(error.to_string().contains("a/model at 1 with 3 dimensions"));
            assert_eq!(error.to_problem().status, 409);
        }
    }
}
