pub use crate::embedded::SolNode;
use crate::embedded::{SOL_NODES, lookup};

pub fn node_info(node_id: &str) -> Option<&'static SolNode> {
    lookup(SOL_NODES, node_id)
}

pub fn node_name(node_id: &str) -> Option<&'static str> {
    node_info(node_id).map(|node| node.value)
}

pub fn node_and_planet(node_name: &str) -> Option<(&str, &str)> {
    let (node, planet) = node_name.trim().strip_suffix(')')?.rsplit_once('(')?;
    Some((node.trim(), planet.trim()))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn embedded_tables_sorted() {
        assert!(SOL_NODES.is_sorted_by(|a, b| a.0 < b.0));
    }

    #[test]
    fn node_and_planet_split() {
        assert_eq!(
            node_name("SolNode27").and_then(node_and_planet),
            Some(("E Prime", "Earth"))
        );
        assert_eq!(
            node_and_planet(" Galatea (Neptune) "),
            Some(("Galatea", "Neptune"))
        );
        assert_eq!(node_and_planet("Galatea"), None);
    }

    #[test]
    fn known_node_names() {
        assert_eq!(node_name("SolNode1"), Some("Galatea (Neptune)"));
        assert_eq!(
            node_name("EarthToVenusJunction"),
            Some("Venus Junction (Earth)")
        );
        assert_eq!(node_name("SolNode850"), Some("Köbinn West (Höllvania)"));
        assert_eq!(node_name("CetusHub4"), Some("Cetus (Earth)"));
    }

    #[test]
    fn unknown_node_is_none() {
        assert_eq!(node_name("NotARealNode"), None);
    }
}
