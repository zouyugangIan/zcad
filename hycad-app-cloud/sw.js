// Service Worker for Hy-CAD Cloud Application
// Provides offline support and caching for better performance

const CACHE_NAME = 'hycad-cloud-v1';
const STATIC_CACHE_NAME = 'hycad-static-v1';
const DYNAMIC_CACHE_NAME = 'hycad-dynamic-v1';

// Files to cache for offline use
const STATIC_FILES = [
    '/',
    '/index.html',
    '/pkg/hycad_app_cloud.js',
    '/pkg/hycad_app_cloud_bg.wasm',
    '/manifest.json',
    // Add other static assets
];

// Install event - cache static files
self.addEventListener('install', event => {
    console.log('Service Worker: Installing...');
    
    event.waitUntil(
        caches.open(STATIC_CACHE_NAME)
            .then(cache => {
                console.log('Service Worker: Caching static files');
                return cache.addAll(STATIC_FILES);
            })
            .then(() => {
                console.log('Service Worker: Static files cached');
                return self.skipWaiting();
            })
            .catch(error => {
                console.error('Service Worker: Failed to cache static files', error);
            })
    );
});

// Activate event - clean up old caches
self.addEventListener('activate', event => {
    console.log('Service Worker: Activating...');
    
    event.waitUntil(
        caches.keys()
            .then(cacheNames => {
                return Promise.all(
                    cacheNames.map(cacheName => {
                        if (cacheName !== STATIC_CACHE_NAME && cacheName !== DYNAMIC_CACHE_NAME) {
                            console.log('Service Worker: Deleting old cache', cacheName);
                            return caches.delete(cacheName);
                        }
                    })
                );
            })
            .then(() => {
                console.log('Service Worker: Activated');
                return self.clients.claim();
            })
    );
});

// Fetch event - serve cached files or fetch from network
self.addEventListener('fetch', event => {
    const { request } = event;
    const url = new URL(request.url);
    
    // Handle different types of requests
    if (request.method === 'GET') {
        if (isStaticFile(request.url)) {
            // Static files - cache first strategy
            event.respondWith(cacheFirst(request));
        } else if (isWasmFile(request.url)) {
            // WebAssembly files - cache first with network fallback
            event.respondWith(cacheFirstWithNetworkFallback(request));
        } else if (isDxfFile(request.url)) {
            // DXF files - network first with cache fallback
            event.respondWith(networkFirstWithCacheFallback(request));
        } else {
            // Other requests - network first
            event.respondWith(networkFirst(request));
        }
    }
});

// Cache first strategy - for static files
async function cacheFirst(request) {
    try {
        const cachedResponse = await caches.match(request);
        if (cachedResponse) {
            return cachedResponse;
        }
        
        const networkResponse = await fetch(request);
        if (networkResponse.ok) {
            const cache = await caches.open(STATIC_CACHE_NAME);
            cache.put(request, networkResponse.clone());
        }
        return networkResponse;
    } catch (error) {
        console.error('Cache first strategy failed:', error);
        return new Response('Offline - resource not available', { status: 503 });
    }
}

// Cache first with network fallback - for WASM files
async function cacheFirstWithNetworkFallback(request) {
    try {
        const cachedResponse = await caches.match(request);
        if (cachedResponse) {
            return cachedResponse;
        }
        
        const networkResponse = await fetch(request);
        if (networkResponse.ok) {
            const cache = await caches.open(DYNAMIC_CACHE_NAME);
            cache.put(request, networkResponse.clone());
        }
        return networkResponse;
    } catch (error) {
        console.error('Cache first with network fallback failed:', error);
        return new Response('Network error', { status: 503 });
    }
}

// Network first with cache fallback - for dynamic content
async function networkFirstWithCacheFallback(request) {
    try {
        const networkResponse = await fetch(request);
        if (networkResponse.ok) {
            const cache = await caches.open(DYNAMIC_CACHE_NAME);
            cache.put(request, networkResponse.clone());
        }
        return networkResponse;
    } catch (error) {
        console.log('Network failed, trying cache:', error);
        const cachedResponse = await caches.match(request);
        if (cachedResponse) {
            return cachedResponse;
        }
        return new Response('Offline - resource not available', { status: 503 });
    }
}

// Network first strategy - for API calls
async function networkFirst(request) {
    try {
        return await fetch(request);
    } catch (error) {
        console.error('Network request failed:', error);
        return new Response('Network error', { status: 503 });
    }
}

// Helper functions to identify file types
function isStaticFile(url) {
    return url.includes('.html') || 
           url.includes('.css') || 
           url.includes('.js') || 
           url.includes('.png') || 
           url.includes('.jpg') || 
           url.includes('.svg') ||
           url.endsWith('/');
}

function isWasmFile(url) {
    return url.includes('.wasm');
}

function isDxfFile(url) {
    return url.includes('.dxf') || url.includes('.dwg');
}

// Handle background sync for file uploads
self.addEventListener('sync', event => {
    if (event.tag === 'file-upload') {
        event.waitUntil(handleFileUploadSync());
    }
});

async function handleFileUploadSync() {
    try {
        // Get pending uploads from IndexedDB
        const pendingUploads = await getPendingUploads();
        
        for (const upload of pendingUploads) {
            try {
                await uploadFile(upload);
                await removePendingUpload(upload.id);
                console.log('Background sync: File uploaded successfully');
            } catch (error) {
                console.error('Background sync: Failed to upload file', error);
            }
        }
    } catch (error) {
        console.error('Background sync failed:', error);
    }
}

// IndexedDB operations for offline file management
async function getPendingUploads() {
    return new Promise((resolve, reject) => {
        const request = indexedDB.open('HyCADOffline', 1);
        
        request.onerror = () => reject(request.error);
        request.onsuccess = () => {
            const db = request.result;
            const transaction = db.transaction(['uploads'], 'readonly');
            const store = transaction.objectStore('uploads');
            const getAllRequest = store.getAll();
            
            getAllRequest.onsuccess = () => resolve(getAllRequest.result);
            getAllRequest.onerror = () => reject(getAllRequest.error);
        };
        
        request.onupgradeneeded = () => {
            const db = request.result;
            if (!db.objectStoreNames.contains('uploads')) {
                db.createObjectStore('uploads', { keyPath: 'id' });
            }
        };
    });
}

async function removePendingUpload(id) {
    return new Promise((resolve, reject) => {
        const request = indexedDB.open('HyCADOffline', 1);
        
        request.onsuccess = () => {
            const db = request.result;
            const transaction = db.transaction(['uploads'], 'readwrite');
            const store = transaction.objectStore('uploads');
            const deleteRequest = store.delete(id);
            
            deleteRequest.onsuccess = () => resolve();
            deleteRequest.onerror = () => reject(deleteRequest.error);
        };
    });
}

async function uploadFile(upload) {
    const response = await fetch('/api/upload', {
        method: 'POST',
        body: upload.data,
        headers: {
            'Content-Type': 'application/octet-stream',
            'X-Filename': upload.filename
        }
    });
    
    if (!response.ok) {
        throw new Error(`Upload failed: ${response.status}`);
    }
    
    return response;
}

// Handle push notifications for collaborative features
self.addEventListener('push', event => {
    if (event.data) {
        const data = event.data.json();
        const options = {
            body: data.body,
            icon: '/icon-192.png',
            badge: '/badge-72.png',
            tag: 'hycad-notification',
            data: data.data
        };
        
        event.waitUntil(
            self.registration.showNotification(data.title, options)
        );
    }
});

// Handle notification clicks
self.addEventListener('notificationclick', event => {
    event.notification.close();
    
    event.waitUntil(
        clients.openWindow('/')
    );
});

// Periodic background sync for cache cleanup
self.addEventListener('periodicsync', event => {
    if (event.tag === 'cache-cleanup') {
        event.waitUntil(cleanupOldCaches());
    }
});

async function cleanupOldCaches() {
    try {
        const cacheNames = await caches.keys();
        const oldCaches = cacheNames.filter(name => 
            name.startsWith('hycad-') && 
            name !== STATIC_CACHE_NAME && 
            name !== DYNAMIC_CACHE_NAME
        );
        
        await Promise.all(oldCaches.map(name => caches.delete(name)));
        console.log('Cache cleanup completed');
    } catch (error) {
        console.error('Cache cleanup failed:', error);
    }
}

// Message handling for communication with main thread
self.addEventListener('message', event => {
    if (event.data && event.data.type) {
        switch (event.data.type) {
            case 'SKIP_WAITING':
                self.skipWaiting();
                break;
            case 'CACHE_FILE':
                cacheFile(event.data.url);
                break;
            case 'CLEAR_CACHE':
                clearAllCaches();
                break;
            default:
                console.log('Unknown message type:', event.data.type);
        }
    }
});

async function cacheFile(url) {
    try {
        const cache = await caches.open(DYNAMIC_CACHE_NAME);
        await cache.add(url);
        console.log('File cached:', url);
    } catch (error) {
        console.error('Failed to cache file:', error);
    }
}

async function clearAllCaches() {
    try {
        const cacheNames = await caches.keys();
        await Promise.all(cacheNames.map(name => caches.delete(name)));
        console.log('All caches cleared');
    } catch (error) {
        console.error('Failed to clear caches:', error);
    }
}