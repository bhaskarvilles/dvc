# Nexus DVCS - Architecture Documentation

## Overview

Nexus is a next-generation distributed version control system built in Rust, designed specifically for modern workflows involving monorepos, large binary files, and AI model versioning.

## System Architecture

### High-Level Components

```
┌─────────────────────────────────────────────────────────────┐
│                     CLI Layer (main.rs)                     │
│  Commands: init, add, commit, push, pull, merge, clone     │
└────────────────────────┬────────────────────────────────────┘
                         │
┌────────────────────────▼────────────────────────────────────┐
│              Repository Manager (core/repository.rs)        │
│  - Repository lifecycle (init, open)                        │
│  - Object storage/retrieval (blobs, trees, commits)         │
│  - Configuration management                                 │
└─────┬──────────┬──────────┬──────────┬──────────────────────┘
      │          │          │          │
      ▼          ▼          ▼          ▼
┌─────────┐ ┌────────┐ ┌────────┐ ┌──────────┐
│ Storage │ │  Core  │ │ Merge  │ │ Partial  │
│  Layer  │ │  VCS   │ │ Engine │ │  Clone   │
└─────────┘ └────────┘ └────────┘ └──────────┘
```

## Core Components

### 1. Storage Layer (`src/storage/`)

#### Content-Addressable Storage (CAS)
- **File**: `cas.rs`
- **Purpose**: Store and retrieve objects using content-based addressing
- **Key Features**:
  - BLAKE3 hashing for object IDs
  - Automatic compression (zstd) for objects > 1KB
  - Deduplication at object level
  - Efficient filesystem layout (256 subdirectories)

**Object Types**:
- `Blob`: File content
- `Tree`: Directory structure
- `Commit`: Snapshot with metadata
- `Tag`: Named reference
- `Chunk`: Large file chunk

#### Chunking Engine
- **File**: `chunker.rs`
- **Purpose**: Split large files into variable-size chunks
- **Algorithm**: FastCDC (Fast Content-Defined Chunking)
- **Configuration**:
  - Min chunk: 2KB
  - Avg chunk: 8KB
  - Max chunk: 64KB
- **Benefits**: Better deduplication for similar large files

#### Deduplication Engine
- **File**: `dedup.rs`
- **Purpose**: Manage chunk-level deduplication with reference counting
- **Features**:
  - Automatic reference counting
  - Garbage collection support
  - Deduplication statistics

### 2. Core Version Control (`src/core/`)

#### Objects
- **File**: `objects.rs`
- **Components**:
  - `Blob`: Raw file content
  - `Tree`: Directory with entries (name, mode, object_id)
  - `Commit`: Snapshot with tree, parents, author, message, metadata
  - `Tag`: Named reference with tagger and message

**Metadata Support**:
Commits include a `metadata` field (HashMap) for storing:
- AI model hyperparameters
- Training metrics
- Experiment IDs
- Custom key-value pairs

#### References
- **File**: `refs.rs`
- **Purpose**: Manage branches, tags, and HEAD
- **Reference Types**:
  - `Direct`: Points directly to commit ID
  - `Symbolic`: Points to another reference (e.g., HEAD → refs/heads/main)

**Operations**:
- Create/delete branches
- Resolve reference chains
- List branches/tags
- Get current branch

#### Repository
- **File**: `repository.rs`
- **Purpose**: High-level repository operations
- **Features**:
  - Initialize new repository
  - Open existing repository
  - Store/retrieve objects
  - Commit creation
  - Configuration management

### 3. Merge Engine (`src/merge/`)

#### CRDT-Based Merge
- **File**: `crdt.rs`
- **Library**: Automerge
- **Supported Formats**:
  - **Text files**: Operational transformation for concurrent edits
  - **JSON files**: Map-based CRDT for structured data
  - **Binary files**: Fallback to three-way merge

**Conflict Resolution**:
- Automatic resolution for compatible changes
- Conflict reporting for incompatible changes
- Deterministic merge outcomes

#### Three-Way Merge
- **File**: `three_way.rs`
- **Purpose**: Traditional merge algorithm for binary files
- **Strategy**:
  1. If all identical → no merge needed
  2. If one matches base → take the other
  3. If both different → report conflict

### 4. Partial Clone (`src/partial/`)

#### Smart Filtering
- **File**: `filter.rs`
- **Filter Types**:
  - **Path patterns**: Glob-based (e.g., `*.py`)
  - **Size limits**: Max file size
  - **Extensions**: File type filtering
  - **Semantic**: AI model-specific filters

**Semantic Filters**:
- `Checkpoints`: Only model checkpoints
- `FinalModels`: Only final/best models
- `MetricThreshold`: Models above metric threshold
- `Experiments`: Specific experiment IDs

**Estimation**:
- Predict download size based on filters
- Calculate reduction ratio

#### Semantic History
- **File**: `semantic.rs`
- **Purpose**: AI model versioning and tracking
- **Metadata**:
  - Model name, architecture, framework
  - Hyperparameters (HashMap)
  - Training metrics (accuracy, loss, etc.)
  - Dataset information
  - Experiment ID
  - Checkpoint number
  - Parent model (for fine-tuning lineage)

**Queries**:
- Find by experiment ID
- Find final models
- Find checkpoints
- Find by metric threshold
- Get model lineage
- Compare models

## Data Flow

### Commit Flow

```
1. User modifies files
2. `nexus add` → Stage files
3. `nexus commit` → Create commit
   ├─ Hash file content → Blob objects
   ├─ Build tree structure → Tree objects
   ├─ Create commit object with metadata
   ├─ Store in CAS
   └─ Update branch reference
```

### Merge Flow

```
1. `nexus merge branch-name`
2. Find common ancestor (base)
3. Get current HEAD (ours)
4. Get branch HEAD (theirs)
5. For each file:
   ├─ If text/JSON → CRDT merge
   ├─ If binary → Three-way merge
   └─ Collect conflicts
6. Create merge commit
7. Update HEAD
```

### Partial Clone Flow

```
1. `nexus clone --partial --filter "*.py"`
2. Fetch repository metadata
3. Apply filters to object list
4. Download only matching objects
5. Build working directory
```

## Storage Format

### Directory Structure

```
.nexus/
├── config.json          # Repository configuration
├── HEAD                 # Current branch reference
├── objects/             # Content-addressable storage
│   ├── 00/              # First 2 hex digits
│   │   └── <rest-of-hash>
│   ├── 01/
│   └── ...
└── refs/
    ├── heads/           # Branches
    │   ├── main
    │   └── feature-x
    ├── tags/            # Tags
    └── remotes/         # Remote branches
```

### Object Format

All objects are serialized using `bincode` and optionally compressed with `zstd`:

```rust
struct StoredObject {
    id: ObjectId,           // BLAKE3 hash
    object_type: ObjectType, // Blob, Tree, Commit, etc.
    size: u64,              // Uncompressed size
    data: Vec<u8>,          // Serialized content
    compressed: bool,       // Compression flag
}
```

## Performance Characteristics

### Storage Efficiency
- **Deduplication**: Chunk-level for large files
- **Compression**: zstd level 3 for objects > 1KB
- **Expected savings**: 50-70% for similar AI models

### Merge Performance
- **CRDT merges**: O(n) where n = file size
- **Conflict detection**: Automatic for text/JSON
- **Binary merges**: O(n) three-way comparison

### Partial Clone
- **Bandwidth savings**: 70-90% for filtered clones
- **Lazy fetching**: On-demand object retrieval (future)

## Security Considerations

- **Content integrity**: BLAKE3 hashing verifies all objects
- **Collision resistance**: 256-bit hash space
- **Compression**: No encryption (future feature)

## Future Enhancements

1. **Real-Time Collaboration**
   - WebSocket-based sync
   - Operational transformation
   - Presence awareness

2. **Performance Optimizations**
   - Parallel object processing
   - Incremental compression
   - Smart caching

3. **Advanced Features**
   - Distributed garbage collection
   - Delta compression
   - Multi-protocol remotes (HTTP, SSH, S3)

## Design Decisions

### Why BLAKE3?
- Faster than SHA-256 (5-10x)
- Parallelizable
- Cryptographically secure

### Why Automerge for CRDTs?
- Mature library
- Proven in production
- Supports multiple data types

### Why Rust?
- Memory safety without GC
- Zero-cost abstractions
- Excellent async support
- Strong type system

## Testing Strategy

- **Unit tests**: Each module independently
- **Integration tests**: End-to-end workflows
- **Benchmarks**: Performance regression testing
- **Property tests**: Using `proptest` for invariants
