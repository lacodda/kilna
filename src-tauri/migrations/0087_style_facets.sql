-- What a style is found by (v1.5, ADR 0165): its era, its genre, its
-- technique and the script a lettering holds in - `axis:value` tags of
-- `style_facet`'s vocabulary, as a JSON list. Nothing while there are none;
-- the starter set gives its own at the next start.
ALTER TABLE style_brick ADD COLUMN facets TEXT;
