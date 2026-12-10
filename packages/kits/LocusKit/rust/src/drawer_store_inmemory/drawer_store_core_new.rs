//! `DrawerStoreCore::new` and the side-table declarations it attaches.
use super::*;

impl DrawerStoreCore {
    /// Attach LocusKit's side declarations to this storage instance:
    /// `LocusKitFactDerivations` (`fact_derivation_bindings`),
    /// `LocusKitCanonicalFactValues` (`kg_fact_canonical_values`) and
    /// `GLKRecallRatings` (`recall_ratings`, declared in this kit).
    ///
    /// A kit opens its declaration on a storage instance before its first
    /// read or write there (settled S-205 item 5), and PersistenceKit refuses
    /// row operations on a table not declared on that instance. GLK applies
    /// these three with `open` at provision and migration; nothing else
    /// declares them when an estate is reopened on a fresh instance. For each
    /// one: a ledger version equal to the declaration's attaches it with
    /// `open_existing` (validation and registration only: no DDL, no write).
    /// A version of 0 means it was never applied (a bare LocusKit estate, or
    /// a composite estate whose own open declares the tables), and any other
    /// version is a migration's duty; both are left alone, because a read
    /// path never creates a table and a `recall_ratings` read never writes.
    /// Per PersistenceKit's contract for `current_schema_version_for`, an
    /// absent ledger reads 0 (not applied) and any other failure of the
    /// version call on SQLite, PostgreSQL and InMemory is an error, never read
    /// as 0 (a conformer with no per-kit ledger answers with its global
    /// version, the trait default). That error, and one `open_existing`
    /// returns, is returned as `LocusKitError::Storage`.
    fn attach_side_declarations(storage: &dyn Storage) -> Result<(), LocusKitError> {
        for declaration in [
            crate::fact_derivation_binding::FactDerivationBindingStore::schema_declaration(),
            crate::fact_enumeration::FactCanonicalValueStore::schema_declaration(),
            crate::recall_rating::recall_ratings_schema(),
        ] {
            let applied = storage
                .current_schema_version_for(&declaration.kit_id)
                .map_err(LocusKitError::Storage)?;
            if applied == declaration.version {
                storage
                    .open_existing(&declaration)
                    .map_err(LocusKitError::Storage)?;
            }
        }
        Ok(())
    }

    /// Open the core over a `Storage` handle. Opens the LocusKit schema
    /// (idempotent — re-opening an existing estate is a no-op for tables,
    /// generated columns, and indices), attaches the side declarations the
    /// ledger already carries (`attach_side_declarations`), and writes the
    /// v1 manifest defaults
    /// using `INSERT OR IGNORE` semantics (values written on a prior open
    /// stay authoritative).
    ///
    /// `now` is the deterministic clock value used to seed the
    /// `created_at` and `last_modified` manifest rows on first open.
    ///
    /// `pub(crate)`: external callers must go through `InMemoryDrawerStore`
    /// or another backend-typed newtype so the backend is always visible at
    /// the construction site.
    pub(crate) fn new(
        storage: Arc<dyn Storage>,
        now: i64,
        hlc: Option<HLCGenerator>,
    ) -> Result<Self, LocusKitError> {
        storage
            .open(&schema::schema())
            .map_err(LocusKitError::Storage)?;
        Self::attach_side_declarations(storage.as_ref())?;
        // vocabulary/estate_uuid are set after manifest population below;
        // freeze can't fail for the static union but we seed a valid one.
        let seed_vocab = crate::vocabulary::frozen().map_err(|e| {
            LocusKitError::InvalidContent(format!("LocusKit vocabulary failed to freeze: {:?}", e))
        })?;
        let mut store = DrawerStoreCore {
            storage,
            source_mutation_observer: Mutex::new(None),
            fact_derivation_acceptance_source: Mutex::new(None),
            // Placeholder; replaced below once the manifest exists.
            hlc: Arc::new(Mutex::new(HLCGenerator::new(0))),
            vocabulary: seed_vocab,
            tunnel_vocabulary: crate::vocabulary::frozen_tunnel().map_err(|e| {
                LocusKitError::InvalidContent(format!("Tunnel vocabulary failed to freeze: {e:?}"))
            })?,
            estate_uuid: Uuid::nil(),
        };
        store.populate_v1_manifest_defaults(now)?;
        // Classify the persisted estate identity ONCE, distinguishing two
        // cases that must NOT be conflated:
        //   • Absent manifest value (fresh estate, key never written) →
        //     the legitimate fresh-estate path.
        //   • Present-but-malformed UUID (non-parseable text) → data
        //     corruption: fail loud with `CorruptStoredValue` rather than
        //     fabricating a random UUID / node 0, which would mask it.
        // The same classified value feeds both the estate uuid and the estate
        // clock's key, so the two can never disagree.
        let identity = store.classify_estate_uuid()?;
        // Establish the clock: the estate's shared one, with an injected
        // generator installed into it; an estate with no stored uuid keys no
        // shared clock, so it gets one of its own.
        // A clock not injected is seeded with the caller's `now`. Without
        // this, a process's first open finds the clock at physical time 0 and
        // the next send() can produce an HLC <= already-committed audit
        // events. Advancing with `now` guarantees the next emitted HLC is
        // strictly after any HLC committed before the restart.
        store.hlc = match (&identity, hlc) {
            (EstateUuidState::Present { raw_text, .. }, Some(g)) => crate::estate_clock::install(raw_text, g),
            (EstateUuidState::Present { raw_text, .. }, None) => {
                let clock = crate::estate_clock::shared(raw_text);
                crate::draw_audit_stamp::draw_audit_stamp(&clock, now)?;
                clock
            }
            (EstateUuidState::Absent, Some(g)) => Arc::new(Mutex::new(g)),
            (EstateUuidState::Absent, None) => {
                let mut gen = HLCGenerator::new(0);
                crate::stamp::stamp(&mut gen, now)?;
                Arc::new(Mutex::new(gen))
            }
        };
        // Freeze the write-gate vocabulary once (freeze-at-instantiation).
        store.vocabulary = crate::vocabulary::frozen().map_err(|e| {
            LocusKitError::InvalidContent(format!("LocusKit vocabulary failed to freeze: {:?}", e))
        })?;
        // Resolve estate uuid from the SAME classified value: present ⇒ the
        // persisted identity; absent ⇒ a fresh mint for this store. A
        // corrupt value already returned `Err` above, so it never reaches
        // here.
        store.estate_uuid = match identity {
            EstateUuidState::Present { uuid, .. } => uuid,
            EstateUuidState::Absent => Uuid::new_v4(),
        };
        Ok(store)
    }
}
