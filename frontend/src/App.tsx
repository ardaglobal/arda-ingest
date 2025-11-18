import { BrowserRouter, Routes, Route } from 'react-router-dom';
import UploadPage from './pages/UploadPage';
import DocumentPage from './pages/DocumentPage';
import BatchDocumentsPage from './pages/BatchDocumentsPage';
import JsonPreviewPage from './pages/JsonPreviewPage';

function App() {
  return (
    <BrowserRouter>
      <Routes>
        <Route path="/" element={<UploadPage />} />
        <Route path="/document/:id" element={<DocumentPage />} />
        <Route path="/batch" element={<BatchDocumentsPage />} />
        <Route path="/preview" element={<JsonPreviewPage />} />
      </Routes>
    </BrowserRouter>
  );
}

export default App;
