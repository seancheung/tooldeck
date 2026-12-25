import { useEffect, useRef, useState } from 'react';
import type { Tool } from './types';

const favoritesKey = 'tooldeck:favorites';

function readFavorites(): string[] {
  try {
    const ids = JSON.parse(localStorage.getItem(favoritesKey) ?? '[]');
    return Array.isArray(ids) ? ids.filter(id => typeof id === 'string') : [];
  } catch { return []; }
}

export function useToolCatalog() {
  const [tools, setTools] = useState<Tool[]>([]);
  const [favorites, setFavorites] = useState(readFavorites);
  const saved = useRef(favorites);
  useEffect(() => {
    if (saved.current === favorites) return;
    try {
      localStorage.setItem(favoritesKey, JSON.stringify(favorites));
      saved.current = favorites;
    } catch { /* Favorites still work for the current session. */ }
  }, [favorites]);

  // Only a successfully loaded, unfiltered catalog establishes which IDs are gone.
  function replaceTools(list: Tool[]) {
    const ids = new Set(list.map(tool => tool.manifest.id));
    setTools(list);
    setFavorites(current => current.every(id => ids.has(id)) ? current : current.filter(id => ids.has(id)));
  }

  function clearTools() {
    setTools([]);
  }

  function removeTool(id: string) {
    setTools(current => current.filter(tool => tool.manifest.id !== id));
    setFavorites(current => current.filter(item => item !== id));
  }

  function toggleFavorite(id: string) {
    setFavorites(current => current.includes(id) ? current.filter(item => item !== id) : [...current, id]);
  }

  return { tools, favorites, replaceTools, clearTools, removeTool, toggleFavorite };
}
